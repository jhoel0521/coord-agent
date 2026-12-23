import { EmptyState } from '../components/Notice';
import type { Board, Filter } from '../lib/types';

export type DecisionsProps = { board: Board; filter: Filter };

export function Decisions(_props: DecisionsProps) {
  return <EmptyState>La bandeja de decisiones todavía no está armada.</EmptyState>;
}
