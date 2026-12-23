import { percent } from '../lib/format';

export type ProgressBarProps = { done: number; total: number; label: string };

/** `label` dice de qué es el avance, para lectores de pantalla. */
export function ProgressBar({ done, total, label }: ProgressBarProps) {
  const value = percent(done, total);
  if (value === null) return <p className="text-xs text-muted">Sin medir todavía</p>;
  return (
    <div className="flex items-center gap-2">
      <div
        role="progressbar"
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={value}
        aria-valuetext={`${done} de ${total}`}
        className="h-2 min-w-0 flex-1 overflow-hidden rounded-sm bg-raised"
      >
        <div className="h-full rounded-sm bg-ink" style={{ width: `${value}%` }} />
      </div>
      {/* Ancho fijo: las barras de varios agentes quedan alineadas y se comparan. */}
      <span className="w-32 text-right text-xs whitespace-nowrap text-muted tabular-nums">
        {done} de {total} · <span className="text-sm font-semibold text-ink">{value} %</span>
      </span>
    </div>
  );
}
