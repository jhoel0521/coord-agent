import { dayOf } from './format';
import type { ChatEvent, Id } from './types';

export type Row =
  | { type: 'day'; key: string; label: string }
  | { type: 'unread'; key: string }
  | { type: 'event'; key: string; event: ChatEvent }
  | { type: 'fold'; key: string; events: ChatEvent[] };

const FOLDABLE = new Set(['card_started', 'card_done', 'card_important', 'card_read', 'card_unread', 'note']);
const ENOUGH = 3;

interface Options {
  /** Hasta dónde se había leído al abrir: solo eso se pliega. */
  read: Id;
  firstUnread: Id | null;
  /** Hechos que tienen que quedar a la vista, como el que trajo una búsqueda. */
  keep: ReadonlySet<Id>;
}

export function buildRows(events: ChatEvent[], { read, firstUnread, keep }: Options): Row[] {
  const rows: Row[] = [];
  let day = '';
  let run: ChatEvent[] = [];
  const close = (): void => {
    const last = run.at(-1);
    if (last && run.length >= ENOUGH) rows.push({ type: 'fold', key: `f${last.id}`, events: run });
    else for (const event of run) rows.push({ type: 'event', key: `e${event.id}`, event });
    run = [];
  };
  for (const event of events) {
    const label = dayOf(event.at);
    if (label !== day) {
      close();
      day = label;
      rows.push({ type: 'day', key: `d${event.id}`, label });
    }
    if (event.id === firstUnread) {
      close();
      rows.push({ type: 'unread', key: 'unread' });
    }
    if (FOLDABLE.has(event.kind) && event.id <= read && !keep.has(event.id)) run.push(event);
    else {
      close();
      rows.push({ type: 'event', key: `e${event.id}`, event });
    }
  }
  close();
  return rows;
}
