import { useCallback, useEffect, useRef, useState } from 'react';
import { ApiError, api, messageOf } from './api';
import { onSent } from './outbox';
import type { ChatEvent, ChatInfo, EventsPage, Id, Receipt } from './types';

const EVERY = 5_000;

/** Lo que cuenta como sin leer, igual que en el servidor. */
const COUNTS = new Set(['message', 'question', 'applied', 'card_done', 'card_important', 'blocked']);
export const countsAsUnread = (event: ChatEvent): boolean => event.author === 'agent' && COUNTS.has(event.kind);

/** Dónde empieza a leer la persona al abrir. */
export type Anchor = { type: 'end' } | { type: 'unread'; id: Id } | { type: 'event'; id: Id };

export interface ChatState {
  status: 'loading' | 'ready' | 'missing' | 'error';
  error: string | null;
  chat: ChatInfo | null;
  events: ChatEvent[];
  hasOlder: boolean;
  hasNewer: boolean;
  /** Hasta dónde se había leído al abrir. No cambia mientras el chat está abierto. */
  readAtOpen: Id;
  anchor: Anchor;
  /** Cambia cada vez que se abre en otro punto. */
  opening: number;
  /** El punto pedido ya no está: se abrió en lo último. */
  lost: boolean;
}

const START: ChatState = {
  status: 'loading',
  error: null,
  chat: null,
  events: [],
  hasOlder: false,
  hasNewer: false,
  readAtOpen: 0,
  anchor: { type: 'end' },
  opening: 0,
  lost: false,
};

const page = (id: Id, query = ''): Promise<EventsPage> => api<EventsPage>('GET', `/chats/${id}/events${query}`);

function merge(old: ChatEvent[], extra: ChatEvent[]): ChatEvent[] {
  if (!extra.length) return old;
  const known = new Map(old.map((e) => [e.id, e]));
  let changed = false;
  for (const event of extra) {
    if (!known.has(event.id)) {
      known.set(event.id, event);
      changed = true;
    }
  }
  return changed ? [...known.values()].sort((a, b) => a.id - b.id) : old;
}

/** `delivered_at` y `answered_at` se completan después de escrito el hecho. */
function withReceipts(events: ChatEvent[], receipts: Receipt[] = []): ChatEvent[] {
  const news = new Map(receipts.map((r) => [r.id, r]));
  let changed = false;
  const next = events.map((event) => {
    const receipt = news.get(event.id);
    if (!receipt || (receipt.delivered_at === event.delivered_at && receipt.answered_at === event.answered_at)) return event;
    changed = true;
    return { ...event, delivered_at: receipt.delivered_at, answered_at: receipt.answered_at };
  });
  return changed ? next : events;
}

async function openAt(id: Id, at: Id | null): Promise<Partial<ChatState>> {
  const ready = (p: EventsPage, anchor: Anchor, lost = false): Partial<ChatState> => ({
    status: 'ready',
    error: null,
    chat: p.chat,
    events: withReceipts(p.events, p.receipts),
    hasOlder: p.has_older,
    hasNewer: p.has_newer,
    readAtOpen: p.chat.read_event_id ?? 0,
    anchor,
    lost,
  });
  let lost = false;
  if (at !== null) {
    try {
      return ready(await page(id, `?around=${at}`), { type: 'event', id: at });
    } catch (error) {
      if (!(error instanceof ApiError) || error.status !== 422) throw error;
      lost = true;
    }
  }
  let found = await page(id);
  const read = found.chat.read_event_id ?? 0;
  const first = found.events[0];
  if (!lost && found.has_older && first && first.id > read) {
    // Lo primero sin leer quedó más atrás que lo último.
    found = await page(id, read ? `?around=${read}` : '?after=0');
  }
  const unread = lost ? undefined : found.events.find((e) => e.id > read && countsAsUnread(e));
  return ready(found, unread ? { type: 'unread', id: unread.id } : { type: 'end' }, lost);
}

export interface Chat extends ChatState {
  loadOlder: () => Promise<void>;
  loadNewer: () => Promise<void>;
  open: (at: Id | null, latest?: boolean) => Promise<void>;
  loading: 'older' | 'newer' | null;
}

export function useChat(id: Id, at: Id | null): Chat {
  const [state, setState] = useState<ChatState>(START);
  const [loading, setLoading] = useState<Chat['loading']>(null);
  const live = useRef(state);
  live.current = state;
  /** Se sube al abrir en otro punto: lo que venga de antes ya no sirve. */
  const turn = useRef(0);

  const open = useCallback(
    async (target: Id | null, latest = false): Promise<void> => {
      const mine = ++turn.current;
      try {
        let next = await openAt(id, target);
        if (latest) {
          if (next.hasNewer) {
            const p = await page(id);
            next = { ...next, events: withReceipts(p.events, p.receipts), hasOlder: p.has_older, hasNewer: p.has_newer };
          }
          next = { ...next, anchor: { type: 'end' }, lost: false };
        }
        if (mine === turn.current) setState((s) => ({ ...s, ...next, opening: s.opening + 1 }));
      } catch (error) {
        if (mine !== turn.current) return;
        const missing = error instanceof ApiError && error.status === 404;
        setState((s) => (s.status === 'ready' ? s : { ...s, status: missing ? 'missing' : 'error', error: messageOf(error) }));
      }
    },
    [id],
  );

  /** Trae lo nuevo. Si la ventana no llega al final, solo actualiza los recibos: lo nuevo no va pegado a lo viejo. */
  const poll = useCallback(async (): Promise<void> => {
    if (live.current.status !== 'ready') return open(at);
    const mine = turn.current;
    for (;;) {
      const { events, hasNewer } = live.current;
      const last = events.at(-1)?.id ?? 0;
      let p: EventsPage;
      try {
        p = await page(id, `?after=${last}`);
      } catch {
        return; // El aviso de «sin conexión» sale del tablero.
      }
      if (mine !== turn.current) return;
      const next = { ...live.current, chat: p.chat, events: withReceipts(hasNewer ? events : merge(live.current.events, p.events), p.receipts) };
      live.current = next;
      setState((s) => ({ ...s, chat: next.chat, events: withReceipts(hasNewer ? s.events : merge(s.events, p.events), p.receipts) }));
      if (hasNewer || !p.has_newer || !p.events.length) return;
    }
  }, [id, at, open]);

  useEffect(() => {
    void open(at);
  }, [open, at]);

  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let stopped = false;
    let running = false;
    const cycle = async (): Promise<void> => {
      clearTimeout(timer);
      if (running || document.hidden) return;
      running = true;
      const start = Date.now();
      await poll();
      running = false;
      if (!stopped) timer = setTimeout(() => void cycle(), Math.max(1_000, EVERY - (Date.now() - start)));
    };
    timer = setTimeout(() => void cycle(), EVERY);
    const onVisible = (): void => {
      if (document.hidden) clearTimeout(timer);
      else void cycle();
    };
    document.addEventListener('visibilitychange', onVisible);
    const stop = onSent((chat) => {
      if (chat === id) void poll();
    });
    return () => {
      stopped = true;
      clearTimeout(timer);
      document.removeEventListener('visibilitychange', onVisible);
      stop();
    };
  }, [id, poll]);

  const load = useCallback(
    async (side: 'older' | 'newer'): Promise<void> => {
      const { events } = live.current;
      const edge = side === 'older' ? events[0] : events.at(-1);
      if (!edge) return;
      const mine = turn.current;
      setLoading(side);
      try {
        const p = await page(id, side === 'older' ? `?before=${edge.id}` : `?after=${edge.id}`);
        if (mine !== turn.current) return;
        setState((s) => ({
          ...s,
          events: withReceipts(merge(s.events, p.events), p.receipts),
          ...(side === 'older' ? { hasOlder: p.has_older } : { hasNewer: p.has_newer }),
        }));
      } catch {
        /* se vuelve a pedir al seguir desplazando */
      } finally {
        setLoading(null);
      }
    },
    [id],
  );
  const loadOlder = useCallback(() => load('older'), [load]);
  const loadNewer = useCallback(() => load('newer'), [load]);

  return { ...state, loading, open, loadOlder, loadNewer };
}
