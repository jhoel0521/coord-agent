import { formatGb } from '../lib/format';
import type { Host, Lease } from '../lib/types';

export function Ram({ host, running }: { host: Pick<Host, 'ram_total_mb' | 'ram_free_mb'>; running: Lease[] }) {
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
