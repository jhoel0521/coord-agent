import type { Board, Card, Decision, Id, Station, UnreadMessage } from './types';

export type Pending =
  | { type: 'question'; key: string; station: Station; decision: Decision }
  | { type: 'killed'; key: string; station: Station; card: Card }
  | { type: 'card'; key: string; station: Station; card: Card }
  | { type: 'messages'; key: string; station: Station; messages: UnreadMessage[] };

export const isOpen = (d: Decision): boolean => d.answer === null && d.applied_at === null;

/** Lo que necesita a la persona, en su orden. `keep` son las preguntas respondidas recién, que siguen a la vista. */
export function pendingOf(board: Board, keep: ReadonlySet<Id> = new Set()): Pending[] {
  const stations = new Map(board.stations.map((s) => [s.id, s]));
  const oldest = <T extends { id: Id }>(a: T, b: T): number => a.id - b.id;
  const list: Pending[] = [];

  const questions = board.decisions.filter((d) => isOpen(d) || keep.has(d.id)).sort(oldest);
  for (const decision of [...questions.filter((d) => d.urgent), ...questions.filter((d) => !d.urgent)]) {
    const station = stations.get(decision.station_id);
    if (station) list.push({ type: 'question', key: `q${decision.id}`, station, decision });
  }

  const cards = board.cards
    .filter((c) => c.important && !c.read_at)
    .sort((a, b) => (a.updated_at ?? '').localeCompare(b.updated_at ?? '') || a.id - b.id);
  for (const card of [...cards.filter((c) => c.killed), ...cards.filter((c) => !c.killed)]) {
    const station = stations.get(card.station_id);
    if (station) list.push({ type: card.killed ? 'killed' : 'card', key: `c${card.id}`, station, card });
  }

  // Los de un mismo agente van juntos, en el lugar del más viejo: se contestan de una vez.
  const byStation = new Map<Id, UnreadMessage[]>();
  for (const message of [...board.messages].sort(oldest)) {
    byStation.set(message.station_id, [...(byStation.get(message.station_id) ?? []), message]);
  }
  for (const [id, messages] of byStation) {
    const station = stations.get(id);
    if (station) list.push({ type: 'messages', key: `m${id}`, station, messages });
  }
  return list;
}

/** Los proyectos en el orden que eligió la persona; los demás, por nombre. */
export function projectsOf(board: Board): string[] {
  const order = board.settings.project_order;
  const place = (p: string): number => (order.includes(p) ? order.indexOf(p) : order.length);
  return [...new Set(board.stations.map((s) => s.project))].sort((a, b) => place(a) - place(b) || a.localeCompare(b, 'es'));
}
