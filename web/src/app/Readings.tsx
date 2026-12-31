import type { ReactNode } from 'react';
import { ago, gigas, percent } from '../lib/format';
import type { Host } from '../lib/types';
import type { Icon } from '../ui/icons';
import { ClockIcon, CpuIcon, MemoryIcon, ThermometerIcon } from '../ui/icons';
import { Meter, Tag } from '../ui/parts';

const OLD = 10 * 60_000;
export const isOld = (host: Host): boolean => !host.seen_at || Date.now() - new Date(host.seen_at).getTime() > OLD;

function Reading({ icon: Glyph, name, value, warn, children }: { icon: Icon; name: string; value: ReactNode; warn?: string | null; children?: ReactNode }) {
  return (
    <div className="grid gap-1.5">
      <div className="flex flex-wrap items-baseline gap-x-2">
        <Glyph size={18} aria-hidden className="shrink-0 self-center text-muted" />
        <span className="flex-1">{name}</span>
        <span className="tnum font-semibold">{value}</span>
      </div>
      {children}
      {warn && <p className="text-small font-medium text-danger">{warn}</p>}
    </div>
  );
}

const NO_DATA = <span className="font-normal text-muted">Sin datos</span>;

/** Memoria, procesador y temperatura. Lo que no se midió se dice; no se supone. */
export function Readings({ host }: { host: Host }) {
  const { ram_total_mb: total, ram_free_mb: free, cpu_pct: cpu, temp_c: temp } = host;
  const low = free !== null && free < host.margin_mb;
  const hot = temp !== null && temp >= host.max_temp;
  return (
    <div className="grid gap-3">
      {isOld(host) && (
        <Tag icon={ClockIcon} tone="warning">
          {host.seen_at ? `Datos de ${ago(host.seen_at)}` : 'Todavía no mandó datos'}
        </Tag>
      )}
      <Reading icon={MemoryIcon} name="Memoria" value={free !== null && total ? `Libres ${gigas(free).replace(' GB', '')} de ${gigas(total)}` : NO_DATA} warn={low ? 'Queda menos de la que usted pidió reservar.' : null}>
        {free !== null && total ? <Meter value={((total - free) / total) * 100} tone={low ? 'danger' : 'info'} label="Memoria en uso" /> : null}
      </Reading>
      <Reading icon={CpuIcon} name="Procesador" value={cpu !== null ? percent(cpu) : NO_DATA}>
        {cpu !== null && <Meter value={cpu} label="Procesador en uso" />}
      </Reading>
      <Reading
        icon={ThermometerIcon}
        name="Temperatura"
        value={temp !== null ? `${Math.round(temp)} °C` : <span className="font-normal text-muted">Sin sensor</span>}
        warn={hot ? `Llegó al máximo de ${host.max_temp} °C: no entran pruebas nuevas.` : null}
      />
    </div>
  );
}
