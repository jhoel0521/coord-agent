import type { ReactNode } from 'react';
import { useState } from 'react';
import { api, messageOf } from '../lib/api';
import { refreshBoard } from '../lib/board';
import { STATUS, ago, fullWhen, timeOf, toolName } from '../lib/format';
import { Link, go } from '../lib/router';
import { toast } from '../lib/toast';
import type { Board, Station } from '../lib/types';
import { Button } from '../ui/Button';
import { Confirm } from '../ui/Sheet';
import { ArchiveIcon, CaretRightIcon, CheckCircleIcon, ClockIcon, EarIcon, HandPalmIcon, HourglassIcon, PlayCircleIcon, QuestionIcon } from '../ui/icons';
import { Tag } from '../ui/parts';
import { Progress } from './Progress';
import { Readings } from './Readings';
import { Tests } from './Tests';

const Fact = ({ name, children }: { name: string; children: ReactNode }) => (
  <div>
    <dt className="text-small text-muted">{name}</dt>
    <dd>{children}</dd>
  </div>
);

export function StatusTag({ station }: { station: Station }) {
  if (station.late) return <Tag icon={ClockIcon} tone="warning">No reportó a su hora</Tag>;
  const look = {
    working: { icon: PlayCircleIcon, tone: 'info' },
    waiting: { icon: QuestionIcon, tone: 'warning' },
    blocked: { icon: HandPalmIcon, tone: 'danger' },
    idle: { icon: HourglassIcon, tone: 'normal' },
    done: { icon: CheckCircleIcon, tone: 'success' },
  } as const;
  return (
    <Tag icon={look[station.status].icon} tone={look[station.status].tone}>
      {STATUS[station.status]}
    </Tag>
  );
}

/** El agente y, debajo, los recursos de su PC. */
export function AgentPanel({ board, station }: { board: Board; station: Station }) {
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const host = board.hosts.find((h) => h.id === station.host_id);

  const remove = async (): Promise<void> => {
    setBusy(true);
    setError(null);
    try {
      await api('DELETE', `/stations/${station.id}`);
      await refreshBoard();
      setConfirm(false);
      go('/chats', { replace: true });
      toast(`Se quitó ${station.section}. Su chat quedó en Archivados.`, [{ label: 'Ver', run: () => go(`/chats/${station.id}`) }]);
    } catch (cause) {
      setError(messageOf(cause));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="grid gap-6 p-4">
      <section className="grid gap-3">
        <h2 className="text-title font-bold">{station.goal || 'Sin objetivo escrito'}</h2>
        <Progress station={station} />
        <div className="flex flex-wrap gap-x-4 gap-y-1">
          <StatusTag station={station} />
          {station.listening && (
            <Tag icon={EarIcon} tone="success">
              Escuchando
            </Tag>
          )}
        </div>
        {station.note && <p className="whitespace-pre-wrap">{station.note}</p>}
        <dl className="grid grid-cols-2 gap-3">
          <Fact name="Último reporte">
            <span title={station.reported_at ? fullWhen(station.reported_at) : undefined}>{station.reported_at ? ago(station.reported_at) : 'Todavía ninguno'}</span>
          </Fact>
          <Fact name="Próximo reporte">{station.status === 'done' || station.status === 'idle' ? 'Cuando retome' : timeOf(board.clock.next)}</Fact>
          <Fact name="Herramienta">
            {toolName(station.tool)}
            {station.model && ` · ${station.model}`}
          </Fact>
          <Fact name="Carpeta">{station.root}</Fact>
          {station.branch && <Fact name="Rama">{station.branch}</Fact>}
        </dl>
      </section>
      {host && (
        <section className="grid gap-3 border-t border-hairline pt-4">
          <Link href={`/pcs/${host.id}`} className="-mx-2 flex min-h-control items-center gap-2 rounded-md px-2 hover:bg-raised">
            <h2 className="flex-1 text-title font-bold">{host.name}</h2>
            <span className="text-small font-medium">Ver la PC</span>
            <CaretRightIcon size={16} weight="bold" aria-hidden />
          </Link>
          <Readings host={host} />
          <Tests board={board} host={host.id} short />
        </section>
      )}
      <section className="border-t border-hairline pt-4">
        <Button icon={ArchiveIcon} onClick={() => setConfirm(true)}>
          Quitar agente
        </Button>
        <p className="mt-2 text-small text-muted">Su chat pasa a Archivados y se puede leer siempre.</p>
      </section>
      {confirm && (
        <Confirm
          title={`¿Quitar ${station.section}?`}
          text="Sus pruebas en marcha pierden el turno y sus tareas salen del tablero. El chat queda en Archivados, y si el agente vuelve, sigue ahí."
          action="Quitar agente"
          busy={busy}
          error={error}
          onConfirm={() => void remove()}
          onClose={() => setConfirm(false)}
        />
      )}
    </div>
  );
}
