import type { ReactNode } from 'react';
import { hostName } from '../lib/board';
import { toolName } from '../lib/format';
import type { Board, Station } from '../lib/types';
import { AgentMark } from '../ui/Arrow';

/** Herramienta y PC: con eso se distinguen dos agentes de la misma sección. */
export const placeOf = (board: Board, station: Station): string => `${toolName(station.tool)} · ${hostName(board, station.host_id)}`;

/** Quién es: sección, proyecto, herramienta y PC. Igual en todas las pantallas. */
export function Who({ board, station, lit, after }: { board: Board; station: Station; lit?: boolean; after?: ReactNode }) {
  return (
    <span className="flex items-start gap-3 text-left">
      <AgentMark lit={lit} />
      <span className="min-w-0 flex-1">
        <span className="block leading-tight font-semibold wrap-anywhere">{station.section}</span>
        <span className="block text-small text-muted wrap-anywhere">
          {station.project} · {placeOf(board, station)}
        </span>
      </span>
      {after}
    </span>
  );
}
