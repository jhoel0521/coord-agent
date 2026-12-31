import { Activity, ArrowDown, CircleMinus, Hourglass, WifiOff } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { ErrorNotice } from '../components/Notice';
import { Loading, Skeleton } from '../components/Skeleton';
import { StatusTag } from '../components/Status';
import { ApiError, useHostDetail } from '../lib/api';
import { formatGb, formatMemory, formatPercent, formatTime, monitorState, type MonitorState } from '../lib/format';
import type { Board, Host, HostDetail as Detail, HostTask, TaskGroup } from '../lib/types';
import { when } from './Agent';
import { Ram } from './Ram';

/** Montada solo mientras está abierta: así deja de pedir los datos al cerrarla. */
export function HostDetail({ board, host, onClose }: { board: Board; host: Host; onClose: () => void }) {
  const detail = useHostDetail(host.id);
  const data = detail.data;
  // Los recursos ya están en el tablero: se ven mientras llega el detalle.
  const shown = data ?? host;
  const state = data && monitorState(data, board.now);
  const running = board.leases.filter((l) => l.host_id === host.id && l.status === 'running');
  // Una versión anterior del servidor no tiene esta consulta.
  const error = detail.error instanceof ApiError && detail.error.status === 405
    ? 'El servidor todavía no puede mostrar los programas de esta PC. Hay que actualizarlo.'
    : detail.error;

  return (
    <Dialog open onClose={onClose} title={host.name}>
      {data && state && <MonitorLine detail={data} state={state} board={board} />}
      {error && <ErrorNotice error={error} onRetry={() => void detail.refetch()} />}

      <section aria-label="Recursos" className="flex flex-col gap-3">
        <Ram host={shown} running={running} />
        <dl className="grid gap-x-6 gap-y-2 text-xs md:grid-cols-3">
          <Resource name="CPU">
            {shown.cpu_pct === null ? 'sin datos' : formatPercent(shown.cpu_pct)}
            {shown.cpu_threads !== null && <span className="font-normal text-muted"> de {shown.cpu_threads} hilos</span>}
          </Resource>
          <Resource name="Temperatura">
            {shown.temp_c === null ? 'sin sensor' : `${Math.round(shown.temp_c)} °C`}
          </Resource>
          <Resource name="Disco"><Disk detail={state === 'active' ? data : undefined} /></Resource>
        </dl>
        {/* Con el monitor activo la hora va en la lista. */}
        {state !== 'active' && shown.seen_at && <p className="text-xs text-muted">Medición: {formatTime(shown.seen_at, board.tz, board.now)}</p>}
      </section>

      {!data && !detail.isError && (
        <Loading label="Cargando los programas…">
          <Skeleton className="h-8 w-full" />
          <Skeleton className="h-32 w-full" />
        </Loading>
      )}
      {data && state === 'active' && <Tasks tasks={data.tasks ?? []} at={formatTime(data.tasks_at!, board.tz, board.now)} />}
    </Dialog>
  );
}

function MonitorLine({ detail, state, board }: { detail: Detail; state: MonitorState; board: Board }) {
  const line = 'flex flex-wrap items-center gap-x-2 gap-y-1 text-xs';
  if (state === 'active') return <p className={line}><StatusTag tone="info" icon={Activity} label="Monitor activo" /></p>;
  if (state === 'waiting') {
    return <p className={line}><StatusTag tone="muted" icon={Hourglass} label="Monitor activado, todavía sin datos" /></p>;
  }
  if (state === 'silent') {
    return (
      <p className={line}>
        <StatusTag tone="warn" icon={WifiOff} label="Monitor sin señales" /> desde {when(detail.tasks_at!, board.tz, board.now)}
      </p>
    );
  }
  return (
    <div className="flex flex-col items-start gap-2 text-xs">
      <StatusTag tone="muted" icon={CircleMinus} label="Monitor apagado" />
      {detail.os.toLowerCase() === 'linux'
        ? <p>Para activarlo, corra en esa PC: <code className="font-mono text-data whitespace-nowrap">coord monitor install</code></p>
        : <p>Por ahora solo se puede activar en una PC con Linux.</p>}
    </div>
  );
}

function Resource({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div className="flex justify-between gap-3 md:flex-col md:justify-start md:gap-1">
      <dt className="text-muted">{name}</dt>
      <dd className="text-right font-semibold md:text-left">{children}</dd>
    </div>
  );
}

function Disk({ detail }: { detail?: Detail }) {
  const free = detail?.disk_free_mb ?? null;
  const busy = detail?.disk_busy_pct ?? null;
  if (free === null && busy === null) return 'sin datos';
  return (
    <>
      {free !== null && <span className="block">{formatGb(free)} libres</span>}
      {busy !== null && <span className="block font-normal text-muted">trabajando el {formatPercent(busy)} del tiempo</span>}
    </>
  );
}

const groups: { value: TaskGroup; label: string }[] = [
  { value: 'tests', label: 'Pruebas' },
  { value: 'agents', label: 'Agentes' },
  { value: 'apps', label: 'Programas' },
  { value: 'system', label: 'Sistema' },
];

type SortKey = 'ram_mb' | 'cpu_pct';

function Tasks({ tasks, at }: { tasks: HostTask[]; at: string }) {
  const [sort, setSort] = useState<SortKey>('ram_mb');
  const other = sort === 'ram_mb' ? 'cpu_pct' : 'ram_mb';
  const sorted = [...tasks].sort((a, b) => b[sort] - a[sort] || b[other] - a[other] || a.name.localeCompare(b.name, 'es'));

  if (tasks.length === 0) return <p className="text-xs text-muted">No llegó ningún programa ({at}).</p>;

  const column = (key: SortKey, label: string) => (
    <th scope="col" aria-sort={sort === key ? 'descending' : undefined} className="w-20 p-0 text-right font-medium">
      <Button
        variant="ghost"
        onClick={() => setSort(key)}
        title={`Ordenar por ${label}`}
        className={`w-full !justify-end !px-0 !text-xs ${sort === key ? '!font-semibold' : '!text-muted'}`}
      >
        {sort === key && <ArrowDown aria-hidden className="size-4" />}{label}
      </Button>
    </th>
  );

  return (
    <table className="w-full table-fixed text-xs">
      <caption className="pb-1 text-left text-muted">Programas que más usan · {at}</caption>
      <thead>
        <tr className="border-b border-hairline">
          <th scope="col" className="p-0 text-left font-medium text-muted">Nombre</th>
          {column('ram_mb', 'RAM')}
          {column('cpu_pct', 'CPU')}
        </tr>
      </thead>
      {groups.map((group) => {
        const own = sorted.filter((t) => t.group === group.value);
        return own.length > 0 && (
          <tbody key={group.value}>
            <tr><th scope="rowgroup" colSpan={3} className="pt-3 pb-1 text-left text-sm font-semibold">{group.label}</th></tr>
            {own.map((task) => (
              <tr key={task.name} className="border-b border-hairline align-top">
                <th scope="row" className="py-2 pr-2 text-left font-normal [overflow-wrap:anywhere]">
                  {task.name}
                  {task.count > 1 && <span className="text-muted"> · {task.count} procesos</span>}
                </th>
                <td className="py-2 text-right whitespace-nowrap">{formatMemory(task.ram_mb)}</td>
                <td className="py-2 text-right whitespace-nowrap">{formatPercent(task.cpu_pct)}</td>
              </tr>
            ))}
          </tbody>
        );
      })}
    </table>
  );
}
