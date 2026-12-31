import { ApiError, api, messageOf } from './api';
import { boardStore, refreshBoard } from './board';
import { createStore, saved, useStore } from './store';
import type { ChatEvent, Id } from './types';

const KEY = 'coord:por-enviar';

export interface Outgoing {
  client_id: string;
  chat_id: Id;
  kind: 'message' | 'task';
  title: string | null;
  text: string | null;
  reply_to: Id | null;
  at: number;
  /** `waiting`: sin red, se repite solo. `failed`: el servidor lo rechazó y dice por qué. */
  state: 'sending' | 'waiting' | 'failed' | 'sent';
  error: string | null;
  event_id: Id | null;
}

const outbox = createStore<Outgoing[]>([]);
export const useOutbox = (): Outgoing[] => useStore(outbox);

const listeners = new Set<(chat: Id) => void>();
export function onSent(listener: (chat: Id) => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

function change(update: (items: Outgoing[]) => Outgoing[]): void {
  outbox.set(update);
  const pending = outbox.get().filter((item) => item.state !== 'sent');
  saved.write(KEY, pending.length ? pending : null);
}

const patch = (id: string, values: Partial<Outgoing>): void =>
  change((items) => items.map((item) => (item.client_id === id ? { ...item, ...values } : item)));

let sending = false;

/** De a uno y en orden: así el agente los lee como la persona los escribió. */
async function flush(): Promise<void> {
  if (sending) return;
  sending = true;
  try {
    for (;;) {
      const next = outbox.get().find((item) => item.state === 'sending' || item.state === 'waiting');
      if (!next) break;
      patch(next.client_id, { state: 'sending' });
      try {
        const { kind, title, text, reply_to, client_id } = next;
        const event = await api<ChatEvent>('POST', `/chats/${next.chat_id}/messages`, {
          kind,
          client_id,
          ...(title ? { title } : {}),
          ...(text ? { text } : {}),
          ...(reply_to ? { reply_to } : {}),
        });
        patch(next.client_id, { state: 'sent', event_id: event.id });
        listeners.forEach((listener) => listener(next.chat_id));
        void refreshBoard();
      } catch (error) {
        const later = !(error instanceof ApiError) || error.offline || error.status === 401;
        patch(next.client_id, { state: later ? 'waiting' : 'failed', error: messageOf(error) });
        if (later) break;
      }
    }
  } finally {
    sending = false;
  }
}

/** Número propio de cada envío: repetirlo no duplica el mensaje. */
function newId(): string {
  // `randomUUID` no existe en http, como en la prueba por la red local.
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  return Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
}

export function enqueue(item: Pick<Outgoing, 'chat_id' | 'kind' | 'title' | 'text' | 'reply_to'>): void {
  change((items) => [
    ...items,
    { ...item, client_id: newId(), at: Date.now(), state: 'sending', error: null, event_id: null },
  ]);
  void flush();
}

export function retry(id: string): void {
  patch(id, { state: 'sending', error: null });
  void flush();
}

export const discard = (id: string): void => change((items) => items.filter((item) => item.client_id !== id));

/** Los ya guardados que el chat muestra desde el servidor. */
export function clearSent(ids?: Set<Id>): void {
  if (outbox.get().some((i) => i.state === 'sent' && (!ids || ids.has(i.event_id ?? -1)))) {
    change((items) => items.filter((i) => i.state !== 'sent' || (ids !== undefined && !ids.has(i.event_id ?? -1))));
  }
}

export function startOutbox(): () => void {
  outbox.set(saved.read<Outgoing[]>(KEY, []).map((item) => ({ ...item, state: item.state === 'failed' ? 'failed' : 'waiting' })));
  // Cada tablero que llega es señal de que hay conexión.
  let last = boardStore.get().since;
  const stop = boardStore.subscribe(() => {
    const { since } = boardStore.get();
    if (since !== last && since !== null) void flush();
    last = since;
  });
  return stop;
}

export function emptyOutbox(): void {
  change(() => []);
}
