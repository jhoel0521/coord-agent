import { api, messageOf } from './api';
import { boardStore, patchBoard, refreshBoard, stationOf } from './board';
import { plural } from './format';
import { go } from './router';
import { toast, toastError } from './toast';
import type { Card, Id } from './types';

export const chatPath = (station: Id, event?: Id | null): string => `/chats/${station}${event ? `?en=${event}` : ''}`;

async function setRead(cards: Card[], read: boolean): Promise<void> {
  const ids = new Set(cards.map((c) => c.id));
  await api('POST', '/cards/read', { ids: [...ids], read });
  patchBoard((board) => {
    if (!read) {
      const missing = cards.filter((c) => !board.cards.some((x) => x.id === c.id));
      return { ...board, cards: [...board.cards.map((c) => (ids.has(c.id) ? { ...c, read_at: null } : c)), ...missing.map((c) => ({ ...c, read_at: null }))] };
    }
    const at = new Date().toISOString();
    return {
      ...board,
      cards: board.cards.map((c) => (ids.has(c.id) ? { ...c, read_at: at } : c)).filter((c) => !(ids.has(c.id) && c.col === 'done')),
    };
  });
  void refreshBoard();
}

/** Marca como leídas y dice dónde quedaron. */
export async function readCards(cards: Card[]): Promise<void> {
  const [first] = cards;
  if (!first) return;
  try {
    await setRead(cards, true);
  } catch (error) {
    toastError(`No se marcó como leído. ${messageOf(error)}`);
    return;
  }
  const { board } = boardStore.get();
  const stations = new Set(cards.map((c) => c.station_id));
  const section = board && stationOf(board, first.station_id)?.section;
  const one = stations.size === 1;
  toast(
    cards.length === 1
      ? `Leído. Quedó en el chat de ${section ?? 'su agente'}.`
      : `${plural(cards.length, 'tarea leída', 'tareas leídas')}. ${one ? `Quedaron en el chat de ${section}.` : 'Quedaron en el chat de cada agente.'}`,
    [
      { label: 'Deshacer', run: () => void setRead(cards, false).catch((error: unknown) => toastError(`No se pudo deshacer. ${messageOf(error)}`)) },
      { label: 'Ver', run: () => go(one ? chatPath(first.station_id, cards.length === 1 ? first.event_id : null) : '/chats') },
    ],
  );
}

export async function readChat(station: Id, upTo: Id): Promise<void> {
  const { unread } = await api<{ unread: number }>('POST', `/chats/${station}/read`, { up_to: upTo });
  patchBoard((board) => ({
    ...board,
    messages: board.messages.filter((m) => m.station_id !== station || m.id > upTo),
    stations: board.stations.map((s) => (s.id === station ? { ...s, unread } : s)),
  }));
}
