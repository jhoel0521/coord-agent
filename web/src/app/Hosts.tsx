import { clsx } from 'clsx';
import { Cpu, Thermometer, WifiOff } from 'lucide-react';
import { useState } from 'react';
import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { LeaseStatus, StatusTag } from '../components/Status';
import { toast } from '../components/Toast';
import { useReleaseLease } from '../lib/api';
import { formatGb, noSignal, osName } from '../lib/format';
import type { Board, Host, Lease } from '../lib/types';
import { when } from './Agent';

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

  return (
    <article className="flex min-w-0 flex-col gap-3 rounded-lg border border-hairline bg-surface p-3 [overflow-wrap:anywhere]">
      <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
        <h3 className="text-base font-semibold break-all">{host.name}</h3>
        <span className="text-xs text-muted">{osName(host.os)}</span>
        {silent && (
          <StatusTag tone="warn" icon={WifiOff} label={host.seen_at ? `Sin señales desde ${when(host.seen_at, board.tz, board.now)}` : 'Sin señales todavía'} />
        )}
        <span className="ml-auto flex items-center gap-3 text-xs text-muted tabular-nums">
          {host.cpu_pct !== null && (
            <span className="inline-flex items-center gap-1"><Cpu aria-hidden className="size-4" />CPU {Math.round(host.cpu_pct)} %</span>
          )}
          <span className={clsx('inline-flex items-center gap-1', host.temp_c !== null && host.temp_c >= host.max_temp && 'font-semibold text-danger')}>
            <Thermometer aria-hidden className="size-4" />
            {host.temp_c === null ? 'sin sensor' : `${Math.round(host.temp_c)} °C`}
          </span>
        </span>
      </div>

      <Ram host={host} running={running} />

      {running.length + queued.length === 0 ? (
        <p className="text-xs text-muted">Sin pruebas en este momento.</p>
      ) : (
        <ul className="divide-y divide-hairline border-t border-hairline">
          {[...running, ...queued].map((lease) => {
            const station = board.stations.find((s) => s.id === lease.station_id);
            return (
              <li key={lease.id} className="flex flex-col gap-1 py-2">
                <div className="flex flex-wrap items-center gap-2">
                  <LeaseStatus lease={lease} />
                  {lease.status === 'queued' && lease.position !== null && (
                    <span className="text-xs font-semibold tabular-nums">{lease.position}.º en la cola</span>
                  )}
                  <Button variant="ghost" onClick={() => onRelease(lease)} className="-my-2 -mr-3 ml-auto" aria-label={`Liberar ${lease.label}`}>Liberar</Button>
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
                  {lease.reason && <span className="block text-warn">{lease.reason}</span>}
                </p>
              </li>
            );
          })}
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

function Ram({ host, running }: { host: Host; running: Lease[] }) {
  const { ram_total_mb: total, ram_free_mb: free } = host;
  if (total === null || free === null) return <p className="text-xs text-muted">Todavía sin datos de RAM.</p>;

  const reserved = running.reduce((sum, l) => sum + l.ram_mb, 0);
  // Lo apartado que las pruebas todavía no usan sale de lo libre.
  const idle = Math.min(free, running.reduce((sum, l) => sum + Math.max(0, l.ram_mb - (l.used_mb ?? 0)), 0));
  const share = (mb: number) => ({ width: `${Math.max(0, (mb / total) * 100)}%` });
  const key = (color: string, label: string, mb: number) => (
    <span className="inline-flex items-center gap-1">
      <span aria-hidden className={`size-3 rounded-sm border border-hairline ${color}`} />
      {label} {formatGb(mb)}
    </span>
  );

  return (
    <div className="flex flex-col gap-1 text-xs tabular-nums">
      <p><b className="text-sm">{formatGb(free)}</b> libres de {formatGb(total)} · {formatGb(reserved)} reservados</p>
      <div
        role="img"
        aria-label={`RAM: ${formatGb(total - free)} en uso, ${formatGb(idle)} apartados sin usar, ${formatGb(free - idle)} disponibles`}
        className="flex h-3 overflow-hidden rounded-sm border border-hairline bg-raised"
      >
        <div className="bg-ink" style={share(total - free)} />
        <div className="bg-muted/50" style={share(idle)} />
      </div>
      <p className="flex flex-wrap gap-x-3 text-muted">
        {key('bg-ink', 'En uso', total - free)}
        {key('bg-muted/50', 'Apartada', idle)}
        {key('bg-raised', 'Disponible', free - idle)}
      </p>
    </div>
  );
}
