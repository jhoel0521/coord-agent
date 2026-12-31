import type { ReactNode } from 'react';
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { readChat } from '../lib/actions';
import { hostName, stationOf } from '../lib/board';
import type { Chat } from '../lib/chat';
import { countsAsUnread, useChat } from '../lib/chat';
import type { ChatDraft } from '../lib/drafts';
import { emptyChatDraft, useDraft } from '../lib/drafts';
import { fullWhen, plural, timeOf, toolName } from '../lib/format';
import type { Outgoing } from '../lib/outbox';
import { clearSent, discard, useOutbox } from '../lib/outbox';
import { go, goBack } from '../lib/router';
import { saved } from '../lib/store';
import type { Row } from '../lib/timeline';
import { buildRows } from '../lib/timeline';
import type { Board, ChatEvent, Id, Station } from '../lib/types';
import { VERY_WIDE, WIDE, useMedia } from '../lib/viewport';
import { AgentMark } from '../ui/Arrow';
import { Button, IconButton } from '../ui/Button';
import { Sheet } from '../ui/Sheet';
import { Toasts } from '../ui/Toasts';
import { cx } from '../ui/cx';
import { ArchiveIcon, ArrowDownIcon, ArrowLeftIcon, CaretDownIcon, InfoIcon, SidebarSimpleIcon } from '../ui/icons';
import { Empty, Notice, Skeleton } from '../ui/parts';
import { AgentPanel } from './AgentPanel';
import type { ComposerHandle } from './Composer';
import { Composer } from './Composer';
import type { EventContext } from './Event';
import { EventRow, OutgoingRow } from './Event';
import { Offline, Shortcuts } from './Shell';

const NEAR = 700;
const AT_END = 48;

function useContextFor(board: Board, id: Id, chat: Chat, actions: Pick<EventContext, 'onJump' | 'onReply'>): EventContext {
  const { events } = chat;
  const archived = Boolean(chat.chat?.archived_at);
  // El tablero cambia cada 5 segundos; lo de este chat, casi nunca. Así no se redibujan miles de renglones.
  const signature = JSON.stringify([board.decisions.filter((d) => d.station_id === id), board.cards.filter((c) => c.station_id === id)]);
  return useMemo(() => {
    const [decisions, cards] = JSON.parse(signature) as [Board['decisions'], Board['cards']];
    const answering = (kind: ChatEvent['kind']): Set<Id> => new Set(events.filter((e) => e.kind === kind && e.reply_to !== null).map((e) => e.reply_to as Id));
    return {
      known: new Map(events.map((e) => [e.id, e])),
      decisions: new Map(decisions.map((d) => [d.id, d])),
      unread: new Map(cards.filter((c) => !c.read_at && c.event_id !== null && (c.important || c.col === 'done')).map((c) => [c.event_id as Id, c])),
      untaken: new Set(cards.filter((c) => c.assigned && c.event_id !== null).map((c) => c.event_id as Id)),
      declined: answering('task_declined'),
      finished: answering('card_done'),
      archived,
      ...actions,
    };
  }, [events, signature, archived, actions]);
}

function Fold({ events, context }: { events: ChatEvent[]; context: EventContext }) {
  const [open, setOpen] = useState(false);
  const first = events[0];
  const last = events.at(-1);
  if (!first || !last) return null;
  const done = events.filter((e) => e.kind === 'card_done').length;
  return (
    <div className="max-w-[44rem]">
      <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="flex min-h-control w-full items-center gap-3 rounded-md text-left text-muted hover:bg-raised hover:text-text">
        <CaretDownIcon size={20} weight="bold" aria-hidden className={cx('shrink-0 transition-transform duration-(--quick)', !open && '-rotate-90')} />
        <span className="flex-1">
          {plural(events.length, 'cambio de tareas', 'cambios de tareas')}
          {done > 0 && `, ${plural(done, 'terminada', 'terminadas')}`}
        </span>
        <span className="tnum text-small">
          {timeOf(first.at)} a {timeOf(last.at)}
        </span>
      </button>
      {open && events.map((event) => <EventRow key={event.id} event={event} context={context} />)}
    </div>
  );
}

function RowView({ row, context }: { row: Row; context: EventContext }) {
  switch (row.type) {
    case 'day':
      return (
        <p className="pt-4 pb-1 text-center text-small font-semibold text-muted first-letter:uppercase">{row.label}</p>
      );
    case 'unread':
      return (
        <div data-unread className="flex items-center gap-3 py-2 text-small font-bold text-action">
          <span className="h-px flex-1 bg-action" />
          Sin leer
          <span className="h-px flex-1 bg-action" />
        </div>
      );
    case 'fold':
      return <Fold events={row.events} context={context} />;
    case 'event':
      return <EventRow event={row.event} context={context} />;
  }
}

const lastId = (row: Row): Id | undefined => (row.type === 'event' ? row.event.id : row.type === 'fold' ? row.events.at(-1)?.id : undefined);

function Timeline({ chat, context, outgoing, keep, onEdit }: { chat: Chat; context: EventContext; outgoing: Outgoing[]; keep: ReadonlySet<Id>; onEdit: (item: Outgoing) => void }) {
  const { events, hasOlder, hasNewer, readAtOpen, anchor, opening, loading, loadOlder, loadNewer, open } = chat;
  const scroller = useRef<HTMLDivElement>(null);
  const atEnd = useRef(true);
  /** Distancia al final antes de sumar hechos arriba: al dibujarlos se conserva. */
  const fromEnd = useRef<number | null>(null);
  const [away, setAway] = useState(false);
  const [news, setNews] = useState(0);
  const readUpTo = useRef(0);
  const readTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const firstUnread = anchor.type === 'unread' ? anchor.id : null;
  const target = anchor.type === 'event' ? anchor.id : null;
  const chatId = chat.chat?.id ?? 0;
  const archived = context.archived;

  const rows = useMemo(() => buildRows(events, { read: readAtOpen, firstUnread, keep }), [events, readAtOpen, firstUnread, keep]);

  const toEnd = useCallback((): void => {
    const element = scroller.current;
    if (element) element.scrollTop = element.scrollHeight;
  }, []);

  /** Se da por leído hasta el último hecho que quedó a la vista. */
  const markRead = useCallback((): void => {
    const element = scroller.current;
    if (!element || archived || document.hidden) return;
    const bottom = element.getBoundingClientRect().bottom - 24;
    let seen = 0;
    const all = element.querySelectorAll<HTMLElement>('[data-id]');
    for (let i = all.length - 1; i >= 0; i--) {
      const item = all[i];
      if (item && item.getBoundingClientRect().top < bottom) {
        seen = Number(item.dataset.id);
        break;
      }
    }
    const from = Math.max(readUpTo.current, readAtOpen);
    if (seen <= from || !events.some((e) => e.id > from && e.id <= seen && countsAsUnread(e))) return;
    clearTimeout(readTimer.current);
    readTimer.current = setTimeout(() => {
      readUpTo.current = seen;
      readChat(chatId, seen).catch(() => {
        readUpTo.current = from;
      });
    }, 600);
  }, [archived, chatId, events, readAtOpen]);

  // Abrir en su punto: lo pedido, lo primero sin leer o lo último.
  useLayoutEffect(() => {
    const element = scroller.current;
    if (!element || opening === 0) return;
    const place = target !== null ? element.querySelector<HTMLElement>(`[data-id="${target}"]`) : element.querySelector<HTMLElement>('[data-unread]');
    if (place) {
      const offset = place.getBoundingClientRect().top - element.getBoundingClientRect().top;
      element.scrollTop += offset - (target !== null ? element.clientHeight / 4 : 8);
    } else toEnd();
    atEnd.current = element.scrollHeight - element.scrollTop - element.clientHeight < AT_END;
    setNews(0);
  }, [opening, target, toEnd]);

  const count = events.length;
  const newest = events.at(-1)?.id ?? 0;
  const before = useRef({ opening, newest, sent: outgoing.length });
  useLayoutEffect(() => {
    const element = scroller.current;
    const last = before.current;
    before.current = { opening, newest, sent: outgoing.length };
    if (!element) return;
    if (fromEnd.current !== null) {
      element.scrollTop = element.scrollHeight - fromEnd.current;
      fromEnd.current = null;
      return;
    }
    if (last.opening !== opening) return;
    if (outgoing.length > last.sent) toEnd();
    else if (newest > last.newest && !hasNewer) {
      if (atEnd.current) toEnd();
      else setNews((n) => n + events.filter((e) => e.id > last.newest && e.author !== 'person').length);
    }
  }, [count, newest, opening, outgoing.length, hasNewer, events, toEnd]);

  useEffect(markRead, [markRead, opening, count]);
  useEffect(() => () => clearTimeout(readTimer.current), []);

  const onScroll = useCallback((): void => {
    const element = scroller.current;
    if (!element) return;
    const rest = element.scrollHeight - element.scrollTop - element.clientHeight;
    atEnd.current = rest < AT_END;
    setAway(rest > element.clientHeight * 1.5);
    if (atEnd.current) setNews(0);
    if (hasOlder && !loading && element.scrollTop < NEAR) {
      void loadOlder();
    } else if (hasNewer && !loading && rest < NEAR) {
      void loadNewer();
    }
    markRead();
  }, [hasOlder, hasNewer, loading, loadOlder, loadNewer, markRead]);

  // La distancia se toma justo antes de dibujar: mientras llegaba lo anterior, la persona siguió subiendo.
  const oldest = events[0]?.id;
  const drawn = useRef({ oldest, opening });
  if (drawn.current.opening === opening && oldest !== undefined && drawn.current.oldest !== undefined && oldest < drawn.current.oldest && scroller.current) {
    fromEnd.current = scroller.current.scrollHeight - scroller.current.scrollTop;
  }
  drawn.current = { oldest, opening };

  // El teclado achica la lista: lo último sigue a la vista, o lo que se está escribiendo.
  const scrolled = useRef(onScroll);
  scrolled.current = onScroll;
  useEffect(() => {
    const element = scroller.current;
    if (!element) return;
    let height = element.clientHeight;
    const observer = new ResizeObserver(() => {
      if (element.clientHeight === height) return;
      height = element.clientHeight;
      if (element.contains(document.activeElement) && document.activeElement !== element) document.activeElement?.scrollIntoView({ block: 'nearest' });
      else if (atEnd.current) toEnd();
      scrolled.current();
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [toEnd]);

  // Lo plegado ocupa poco: puede no alcanzar para llenar la pantalla ni para desplazarse.
  useEffect(() => scrolled.current(), [count, opening, loading]);

  return (
    <>
      <div ref={scroller} onScroll={onScroll} tabIndex={-1} role="log" aria-label="Historial del chat" aria-live="off" className="scroller h-full focus:outline-none">
        <div className="safe-x flex min-h-full max-w-[56rem] flex-col justify-end pb-3 xl:mx-auto">
          {hasOlder ? (
            <p className="py-4 text-center text-small text-muted">{loading === 'older' ? 'Cargando lo anterior…' : 'Suba para ver lo anterior'}</p>
          ) : (
            <p className="py-6 text-center text-small text-muted">Aquí empieza este chat</p>
          )}
          <ol className="grid grid-cols-[minmax(0,1fr)] gap-2">
            {rows.map((row) => (
              <li key={row.key} data-id={lastId(row)} className={cx('min-w-0', target !== null && lastId(row) === target && '-mx-2 rounded-lg bg-action-soft px-2')}>
                <RowView row={row} context={context} />
              </li>
            ))}
            {!hasNewer &&
              outgoing.map((item) => (
                <li key={item.client_id} className="min-w-0">
                  <OutgoingRow item={item} onEdit={() => onEdit(item)} />
                </li>
              ))}
          </ol>
          {events.length === 0 && outgoing.length === 0 && (
            <Empty title="Todavía no hay nada">
              <p>Escríbale cuando quiera. Aquí queda todo lo que pase.</p>
            </Empty>
          )}
          {loading === 'newer' && <p className="py-4 text-center text-small text-muted">Cargando…</p>}
        </div>
      </div>
      {(away || hasNewer || news > 0) && (
        <Button
          icon={ArrowDownIcon}
          aria-label={news > 0 ? `Volver a lo último: ${plural(news, 'nuevo', 'nuevos')}` : 'Volver a lo último'}
          className={cx('appear absolute right-4 bottom-3 rounded-full shadow-float', news === 0 && 'hide-with-keyboard')}
          onClick={() => {
            if (hasNewer) void open(null, true);
            else toEnd();
          }}
        >
          {news > 0 ? plural(news, 'nuevo', 'nuevos') : 'Lo último'}
        </Button>
      )}
    </>
  );
}

function ChatHeader({ section, place, lit, children, onDetails }: { section: string; place: string; lit: boolean; children?: ReactNode; onDetails?: () => void }) {
  const name = (
    <>
      <AgentMark lit={lit} />
      <span className="min-w-0 flex-1">
        <span className="line-clamp-2 text-title leading-tight font-bold wrap-anywhere">{section}</span>
        <span className="line-clamp-2 text-small text-muted">{place}</span>
      </span>
    </>
  );
  return (
    <header className="safe-top shrink-0 border-b border-hairline bg-surface">
      <div className="safe-x flex min-h-16 items-center gap-1 py-2 max-md:pr-1 max-lg:pl-1">
        <IconButton icon={ArrowLeftIcon} label="Volver" onClick={() => goBack('/chats')} className="lg:hidden" />
        <h1 className="min-w-0 flex-1 text-body font-normal">
          {onDetails ? (
            <button type="button" aria-label={`${section}. Ver el agente y su PC`} onClick={onDetails} className="flex min-h-control w-full items-center gap-3 rounded-md px-1 text-left hover:bg-raised">
              {name}
            </button>
          ) : (
            <span className="flex items-center gap-3">{name}</span>
          )}
        </h1>
        {children}
        <Shortcuts />
      </div>
      <Offline />
    </header>
  );
}

const PANEL = 'coord:panel-del-agente';

export function AgentChat({ board, id, at }: { board: Board; id: Id; at: Id | null }) {
  const chat = useChat(id, at);
  const station: Station | undefined = stationOf(board, id);
  const [draft, setDraft] = useDraft<ChatDraft>(`chat:${id}`, emptyChatDraft);
  const latestDraft = useRef(draft);
  latestDraft.current = draft;
  const composer = useRef<ComposerHandle>(null);
  const veryWide = useMedia(VERY_WIDE);
  const wide = useMedia(WIDE);
  const [docked, setDocked] = useState(() => saved.read(PANEL, true));
  const [sheet, setSheet] = useState(false);
  const outbox = useOutbox();
  const { events, open } = chat;
  const info = chat.chat;

  const loaded = useMemo(() => new Set(events.map((e) => e.id)), [events]);
  const outgoing = outbox.filter((item) => item.chat_id === id && !(item.event_id !== null && loaded.has(item.event_id)));
  useEffect(() => clearSent(loaded), [loaded, outbox]);
  useEffect(() => () => clearSent(), []);

  const actions = useMemo(
    () => ({
      onJump: (to: Id): void => {
        const element = document.querySelector(`[data-id="${to}"]`);
        if (element) element.scrollIntoView({ block: 'center', behavior: 'smooth' });
        else go(`/chats/${id}?en=${to}`, { replace: true });
      },
      onReply: (event: ChatEvent): void => {
        setDraft({ ...latestDraft.current, mode: 'message', replyTo: { id: event.id, excerpt: (event.text ?? '').replace(/\s+/g, ' ').slice(0, 120) } });
        requestAnimationFrame(() => composer.current?.focus());
      },
    }),
    [id, setDraft],
  );
  const context = useContextFor(board, id, chat, actions);
  const keep = useMemo(() => new Set([...(at === null ? [] : [at]), ...[...context.unread].filter(([, card]) => card.important).map(([event]) => event)]), [at, context.unread]);

  // En la computadora se puede escribir apenas se abre. En el celular no: taparía el chat con el teclado.
  const ready = chat.status === 'ready';
  useEffect(() => {
    if (ready && wide && at === null) composer.current?.focus();
  }, [ready, wide, at]);

  const section = station?.section ?? info?.section ?? 'Chat';
  const place = station
    ? `${station.project} · ${toolName(station.tool)} · ${hostName(board, station.host_id)}`
    : info
      ? `${info.project} · ${toolName(info.tool)} · ${info.host}`
      : '';
  const showDocked = veryWide && docked && station;

  const toggle = (): void => {
    if (!veryWide) return setSheet(true);
    setDocked(!docked);
    saved.write(PANEL, !docked);
  };

  const edit = (item: Outgoing): void => {
    setDraft({ mode: item.kind, title: item.title ?? '', text: item.text ?? '', replyTo: null });
    discard(item.client_id);
    requestAnimationFrame(() => composer.current?.focus());
  };

  return (
    <div className="chat flex h-full min-w-0">
      <section aria-label={`Chat con ${section}`} className="flex h-full min-w-0 flex-1 flex-col">
        <ChatHeader section={section} place={place} lit={(station?.unread ?? 0) > 0} onDetails={station ? toggle : undefined}>
          {station && (
            <IconButton icon={SidebarSimpleIcon} label={showDocked ? 'Ocultar el agente y su PC' : 'Ver el agente y su PC'} aria-expanded={Boolean(showDocked)} onClick={toggle} className="max-md:hidden [&_svg]:-scale-x-100" />
          )}
        </ChatHeader>
        <div className="relative min-h-0 flex-1">
          {chat.status === 'loading' && (
            <div className="safe-x pt-6">
              <Skeleton rows={5} />
            </div>
          )}
          {chat.status === 'missing' && (
            <Empty title="Ese chat no existe" action={<Button onClick={() => go('/chats', { replace: true })}>Ver los chats</Button>} />
          )}
          {chat.status === 'error' && (
            <Empty title="No se pudo abrir el chat" action={<Button onClick={() => void open(at)}>Intentar de nuevo</Button>}>
              <p>{chat.error}</p>
            </Empty>
          )}
          {ready && <Timeline chat={chat} context={context} outgoing={outgoing} keep={keep} onEdit={edit} />}
          <Toasts />
        </div>
        {ready && chat.lost && (
          <div className="safe-x pb-2">
            <Notice icon={InfoIcon}>Ese punto del chat ya no está. Se abrió en lo último.</Notice>
          </div>
        )}
        {ready && info?.archived_at && (
          <div className="safe-x safe-bottom py-3">
            <Notice icon={ArchiveIcon}>
              <p className="font-semibold">Archivado {fullWhen(info.archived_at)}</p>
              <p className="text-muted">Se puede leer, pero no recibe mensajes. Si el agente vuelve, sigue en este mismo chat.</p>
            </Notice>
          </div>
        )}
        {station && !info?.archived_at && chat.status !== 'missing' && (
          <div className="w-full max-w-[56rem] xl:mx-auto">
            <Composer ref={composer} station={station} draft={draft} setDraft={setDraft} onSend={() => chat.hasNewer && void open(null, true)} />
          </div>
        )}
      </section>
      {showDocked && (
        <aside aria-label="El agente y su PC" className="scroller w-80 shrink-0 border-l border-hairline">
          <AgentPanel board={board} station={station} />
        </aside>
      )}
      {sheet && station && (
        <Sheet title={section} shape="side" onClose={() => setSheet(false)}>
          <AgentPanel board={board} station={station} />
        </Sheet>
      )}
    </div>
  );
}
