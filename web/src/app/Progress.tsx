import type { Station } from '../lib/types';
import { Meter } from '../ui/parts';

/** Avance hacia el objetivo. Sin barra si el agente no dijo cuánto hay. */
export function Progress({ station }: { station: Station }) {
  if (station.total <= 0) return <p className="text-muted">Sin medir todavía</p>;
  const { done, total } = station;
  return (
    <div className="grid gap-1.5">
      <p className="tnum">
        <strong>{done}</strong> de {total}
        {done >= total && ' · Completo'}
      </p>
      <Meter value={(done / total) * 100} tone={done >= total ? 'success' : 'info'} label={`Avance: ${done} de ${total}`} />
    </div>
  );
}
