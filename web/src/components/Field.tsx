import { clsx } from 'clsx';
import { TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';

/** La caja común de campos y selector. */
export const control = clsx(
  'w-full min-w-0 rounded-md border border-line bg-surface px-3 text-base text-ink md:text-sm',
  'transition-colors duration-150 motion-reduce:transition-none placeholder:text-muted',
  'enabled:hover:border-muted aria-invalid:border-danger aria-invalid:enabled:hover:border-danger',
  'disabled:cursor-not-allowed disabled:bg-raised disabled:opacity-60',
);

export type FieldProps = { label: string; hint?: string; error?: string };

export const helpId = (id: string, { hint, error }: Pick<FieldProps, 'hint' | 'error'>) =>
  error || hint ? `${id}-help` : undefined;

export function ErrorText({ id, children }: { id?: string; children: ReactNode }) {
  return (
    <p id={id} className="flex items-start gap-1 text-xs text-danger">
      <TriangleAlert aria-hidden className="mt-0.5 size-3.5 shrink-0" />
      <span className="min-w-0 [overflow-wrap:anywhere]">{children}</span>
    </p>
  );
}

export function Field({ id, label, labelId, hideLabel, hint, error, children }: FieldProps & { id: string; labelId?: string; hideLabel?: boolean; children: ReactNode }) {
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <label id={labelId} htmlFor={id} className={hideLabel ? 'sr-only' : 'text-xs font-medium text-muted'}>{label}</label>
      {children}
      {error
        ? <ErrorText id={`${id}-help`}>{error}</ErrorText>
        : hint && <p id={`${id}-help`} className="text-xs text-muted">{hint}</p>}
    </div>
  );
}
