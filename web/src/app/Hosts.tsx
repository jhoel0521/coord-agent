import { clsx } from 'clsx';
import { Cpu, Thermometer, WifiOff } from 'lucide-react';
import { useRef, useState } from 'react';
import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { LeaseStatus, StatusTag } from '../components/Status';
import { toast } from '../components/Toast';
import { useAdvanceLease, useReleaseLease } from '../lib/api';
import { formatGb, leaseTime, noSignal, osName } from '../lib/format';
import type { Board, Host, Lease, Station } from '../lib/types';
import { when } from './Agent';
import { HostDetail } from './HostDetail';
import { Ram } from './Ram';

export function Hosts({ board, hosts }: { board: Board; hosts: Host[] }) {
  const [releasing, setReleasing] = useState<Lease>();
  const release = useReleaseLease();

  const confirm = () => {
    release.mutate(releasing!.id, {
      onSuccess: () => toast('Reserva liberada'),
      onError: (e) => toast.error(e.message),
      onSettled: () => setReleasing(undefined),
    });
  };

  return (
    <section aria-labelledby="pcs" className="flex flex-col gap-3 border-t border-hairline pt-3">
      <h2 id="pcs" className="text-xl font-semibold">PCs</h2>
      <div className="grid items-start gap-4 lg:grid-cols-2 xl:grid-cols-3">
        {hosts.map((host) => (
          <HostPanel key={host.id} board={board} host={host} onRelease={setReleasing} />
        ))}
      </div>
      <Dialog
        open={releasing !== undefined}
        onClose={() => setReleasing(undefined)}
        title="Liberar la reserva"
        description={releasing?.status === 'running'
          ? `«${releasing.label}» seguirá corriendo, pero su RAM dejará de estar apartada y otra prueba podrá empezar.`
          : `«${releasing?.label}» saldrá de la cola y no se ejecutará.`}
      >
        <div className="flex justify-end gap-2">
          <Button onClick={() => setReleasing(undefined)}>Cancelar</Button>
          <Button variant="danger" busy={release.isPending} onClick={confirm}>Liberar</Button>
        </div>
      </Dialog>
    </section>
  );
}

function HostPanel({ board, host, onRelease }: { board: Board; host: Host; onRelease: (lease: Lease) => void }) {
  const leases = board.leases.filter((l) => l.host_id === host.id);
  const running = leases.filter((l) => l.status === 'running');
  const queued = leases.filter((l) => l.status === 'queued').sort((a, b) => (a.position ?? 0) - (b.position ?? 0));
  const ended = leases.filter((l) => l.ended_at !== null).sort((a, b) => b.ended_at!.localeCompare(a.ended_at!)).slice(0, 3);
  const silent = noSignal(host.seen_at, board.now);
  const [detail, setDetail] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  // La ventana no tiene disparador propio y soltaría el foco.
  const closeDetail = () => {
    setDetail(false);
    setTimeout(() => trigger.current?.focus());
  };

  return (
    <article className="flex min-w-0 flex-col gap-3 rounded-lg border border-hairline bg-surface p-3 [overflow-wrap:anywhere]">
      <div className="flex items-start gap-3">
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
            <h3 className="text-base font-semibold break-all">{host.name}</h3>
            <span className="text-xs text-muted">{osName(host.os)}</span>
            {silent && (
              <StatusTag tone="warn" icon={WifiOff} label={host.seen_at ? `Sin señales desde ${when(host.seen_at, board.tz, board.now)}` : 'Sin señales todavía'} />
            )}
          </div>
          <p className="flex flex-wrap items-center gap-x-3 text-xs text-muted tabular-nums">
            {host.cpu_pct !== null && (
              <span className="inline-flex items-center gap-1"><Cpu aria-hidden className="size-4" />CPU {Math.round(host.cpu_pct)} %</span>
            )}
            <span className={clsx('inline-flex items-center gap-1', host.temp_c !== null && host.temp_c >= host.max_temp && 'font-semibold text-danger')}>
              <Thermometer aria-hidden className="size-4" />
              {host.temp_c === null ? 'sin sensor' : `${Math.round(host.temp_c)} °C`}
            </span>
          </p>
        </div>
        <Button ref={trigger} className="shrink-0" aria-label={`Ver detalle de ${host.name}`} onClick={() => setDetail(true)}>Ver detalle</Button>
      </div>
      {detail && <HostDetail board={board} host={host} onClose={closeDetail} />}

      <Ram host={host} running={running} />

      {running.length + queued.length === 0 ? (
        <p className="text-xs text-muted">Sin pruebas en este momento.</p>
      ) : (
        <ul className="divide-y divide-hairline border-t border-hairline">
          {[...running, ...queued].map((lease) => (
            <LeaseRow key={lease.id} lease={lease} station={board.stations.find((s) => s.id === lease.station_id)} onRelease={onRelease} />
          ))}
        </ul>
      )}

      {ended.length > 0 && (
        <details className="text-xs text-muted">
          <summary className="min-h-11 content-center hover:text-ink active:opacity-70 md:min-h-6">Terminadas hace poco ({ended.length})</summary>
          <ul className="flex flex-col gap-1 pt-1">
            {ended.map((l) => (
              <li key={l.id} className="flex flex-wrap items-center gap-2">
                <LeaseStatus lease={l} />
                <span className="font-mono break-all">{l.label}</span>
                {l.reason && <span>{l.reason}</span>}
              </li>
            ))}
          </ul>
        </details>
      )}
    </article>
  );
}

function LeaseRow({ lease, station, onRelease }: { lease: Lease; station?: Station; onRelease: (lease: Lease) => void }) {
  const advance = useAdvanceLease();
  const row = useRef<HTMLLIElement>(null);
  const queued = lease.status === 'queued';
  const time = lease.status === 'running' ? leaseTime(lease) : null;

  const move = () => {
    const next = !lease.advanced_by;
    advance.mutate({ id: lease.id, advance: next }, {
      onSuccess: () => toast.success(next ? 'Prueba adelantada' : 'Prueba devuelta a la cola'),
      onError: (e) => toast.error(e.message),
      // La fila cambia de lugar y suelta el foco; si ya empezó, queda solo «Liberar».
      onSettled: () => setTimeout(() => {
        if (document.activeElement === document.body) row.current?.querySelector('button')?.focus();
      }),
    });
  };

  return (
    <li ref={row} className="flex flex-col gap-1 py-2">
      <div className="flex flex-wrap items-center gap-2">
        <LeaseStatus lease={lease} />
        {queued && lease.position !== null && (
          <span className="text-xs font-semibold tabular-nums">{lease.position}.º en la cola</span>
        )}
        <span className="-my-2 -mr-3 ml-auto flex">
          {/* Un servidor anterior no manda `advanced_by` ni sabe adelantar. */}
          {queued && lease.advanced_by !== undefined && (
            <Button variant="ghost" busy={advance.isPending} onClick={move} aria-label={`${lease.advanced_by ? 'Devolver a la cola' : 'Poner primera'}: ${lease.label}`}>
              {lease.advanced_by ? 'Devolver a la cola' : 'Poner primera'}
            </Button>
          )}
          <Button variant="ghost" onClick={() => onRelease(lease)} aria-label={`Liberar ${lease.label}`}>Liberar</Button>
        </span>
      </div>
      <p className="font-mono text-data break-all">{lease.label}</p>
      <p className="text-xs text-muted tabular-nums">
        {[station && `${station.project} · ${station.section}`, lease.sub].filter(Boolean).join(' · ')}
      </p>
      <p className="text-xs tabular-nums">
        {lease.status === 'running'
          ? `Reservó ${formatGb(lease.ram_mb)} · usa ${lease.used_mb === null ? '…' : formatGb(lease.used_mb)}`
          : `Pide ${formatGb(lease.ram_mb)}`}
        {` · ${lease.cpu} ${lease.cpu === 1 ? 'hilo' : 'hilos'}`}
        {time && <span className="block">{time}</span>}
        {lease.advanced_by && <span className="block">{lease.advanced_by === 'person' ? 'La adelantó usted' : 'La adelantó el agente'}</span>}
        {lease.reason && <span className="block text-warn">{lease.reason}</span>}
      </p>
    </li>
  );
}
