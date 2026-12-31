import type { InputHTMLAttributes, ReactNode, TextareaHTMLAttributes } from 'react';
import { useId, useLayoutEffect, useRef, useState } from 'react';
import { letters } from '../lib/format';
import { cx } from './cx';
import type { Icon } from './icons';
import { CaretDownIcon, WarningCircleIcon } from './icons';

type Tone = 'normal' | 'success' | 'warning' | 'danger' | 'info' | 'action';

const TONES: Record<Tone, string> = {
  normal: 'text-muted',
  success: 'text-success',
  warning: 'text-warning',
  danger: 'text-danger',
  info: 'text-info',
  action: 'text-action',
};

/** Un estado: ícono y palabra, nunca solo el color. */
export function Tag({ icon: Glyph, tone = 'normal', children }: { icon?: Icon; tone?: Tone; children: ReactNode }) {
  return (
    <span className={cx('inline-flex items-center gap-1 text-small font-medium', TONES[tone])}>
      {Glyph && <Glyph size={16} weight="bold" aria-hidden className="shrink-0" />}
      {children}
    </span>
  );
}

export function Count({ n, label, strong = false }: { n: number; label: string; strong?: boolean }) {
  return (
    <span
      className={cx(
        'tnum inline-grid h-6 min-w-6 shrink-0 place-items-center rounded-full px-1.5 text-small font-bold',
        strong ? 'bg-action text-on-action' : 'bg-text text-bg',
      )}
    >
      <span aria-hidden>{n > 99 ? '99+' : n}</span>
      <span className="sr-only">{label}</span>
    </span>
  );
}

export function Notice({ tone = 'normal', icon: Glyph, children }: { tone?: Tone; icon?: Icon; children: ReactNode }) {
  return (
    <div role={tone === 'danger' ? 'alert' : undefined} className="flex items-start gap-3 rounded-md bg-raised px-4 py-3">
      {Glyph && <Glyph size={20} weight="bold" aria-hidden className={cx('mt-0.5 shrink-0', TONES[tone])} />}
      <div className="min-w-0 flex-1">{children}</div>
    </div>
  );
}

const LIMIT = 600;

/** Texto tal como lo escribieron. Pasado el límite, recortado hasta que se toque. */
export function LongText({ text, className }: { text: string; className?: string }) {
  const [open, setOpen] = useState(false);
  const long = letters(text) > LIMIT;
  const shown = long && !open ? `${[...text].slice(0, LIMIT - 60).join('').replace(/\s+\S*$/, '')}…` : text;
  return (
    <div className={className}>
      <p className="max-w-[68ch] whitespace-pre-wrap">{shown}</p>
      {long && (
        <button
          type="button"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
          className="min-h-control font-semibold underline decoration-border underline-offset-4 hover:decoration-text"
        >
          {open ? 'Ver menos' : 'Ver todo'}
        </button>
      )}
    </div>
  );
}

export function Disclosure({ label, children, className }: { label: string; children: ReactNode; className?: string }) {
  const [open, setOpen] = useState(false);
  const id = useId();
  return (
    <div className={className}>
      <button
        type="button"
        aria-expanded={open}
        aria-controls={id}
        onClick={() => setOpen(!open)}
        className="-ml-2 inline-flex min-h-control items-center gap-1.5 rounded-md px-2 font-medium hover:bg-raised"
      >
        <CaretDownIcon
          size={16}
          weight="bold"
          aria-hidden
          className={cx('transition-transform duration-(--quick)', !open && '-rotate-90')}
        />
        {label}
      </button>
      <div id={id} hidden={!open}>
        {children}
      </div>
    </div>
  );
}

const FIELD =
  'w-full rounded-md border border-border bg-surface px-3 min-h-control transition-colors duration-(--quick) ' +
  'hover:border-text focus-visible:border-focus focus-visible:outline-offset-0 aria-invalid:border-danger disabled:bg-raised disabled:text-muted';

interface FieldProps extends InputHTMLAttributes<HTMLInputElement> {
  label: string;
  hint?: string;
  error?: string | null;
  after?: ReactNode;
}

export function Field({ label, hint, error, after, className, ...rest }: FieldProps) {
  const id = useId();
  return (
    <div className={cx('grid gap-1.5', className)}>
      <label htmlFor={id} className="font-medium">
        {label}
      </label>
      <div className="relative">
        <input
          id={id}
          className={cx(FIELD, after ? 'pr-control' : undefined)}
          aria-invalid={error ? true : undefined}
          aria-describedby={hint || error ? `${id}-d` : undefined}
          {...rest}
        />
        {after && <div className="absolute inset-y-0 right-0 grid place-items-center">{after}</div>}
      </div>
      {(error || hint) && (
        <p id={`${id}-d`} className={cx('flex gap-1.5 text-small', error ? 'font-medium text-danger' : 'text-muted')}>
          {error && <WarningCircleIcon size={18} weight="bold" aria-hidden className="mt-px shrink-0" />}
          {error || hint}
        </p>
      )}
    </div>
  );
}

interface GrowingProps extends TextareaHTMLAttributes<HTMLTextAreaElement> {
  bare?: boolean;
  /** Renglones que muestra antes de desplazarse por dentro. */
  rows?: number;
}

/** Crece con lo que se escribe o se dicta. */
export function GrowingText({ bare, rows = 6, className, value, ...rest }: GrowingProps) {
  const ref = useRef<HTMLTextAreaElement>(null);
  useLayoutEffect(() => {
    const element = ref.current;
    if (!element) return;
    element.style.height = 'auto';
    element.style.height = `${element.scrollHeight + element.offsetHeight - element.clientHeight}px`;
  }, [value]);
  return (
    <textarea
      ref={ref}
      rows={1}
      value={value}
      style={{ maxHeight: `calc(${rows} * 1.5rem + 1.5rem)` }}
      className={cx(
        'block resize-none',
        bare ? 'w-full bg-transparent px-3 py-2.5 focus-visible:outline-none' : cx(FIELD, 'py-2.5'),
        className,
      )}
      {...rest}
    />
  );
}

export function Meter({ value, tone = 'info', label }: { value: number; tone?: 'info' | 'success' | 'warning' | 'danger'; label: string }) {
  const width = Math.max(0, Math.min(100, value));
  const fill = { info: 'bg-info', success: 'bg-success', warning: 'bg-warning', danger: 'bg-danger' }[tone];
  return (
    <div
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(width)}
      className="h-2 overflow-hidden rounded-full bg-hairline"
    >
      <div className={cx('h-full rounded-full transition-[width] duration-500 ease-out', fill)} style={{ width: `${width}%` }} />
    </div>
  );
}

export function Empty({ title, children, action }: { title: string; children?: ReactNode; action?: ReactNode }) {
  return (
    <div className="mx-auto grid max-w-sm justify-items-center gap-3 px-4 py-12 text-center">
      <p className="text-title font-bold">{title}</p>
      {children && <div className="text-muted">{children}</div>}
      {action}
    </div>
  );
}

export function Skeleton({ rows = 4 }: { rows?: number }) {
  return (
    <div role="status" className="grid gap-3">
      <span className="sr-only">Cargando</span>
      {Array.from({ length: rows }, (_, i) => (
        <div key={i} aria-hidden className="breathe h-20 rounded-lg bg-raised" style={{ animationDelay: `${i * 90}ms` }} />
      ))}
    </div>
  );
}

interface SegmentsProps<T extends string> {
  name: string;
  label: string;
  value: T;
  options: { value: T; label: string; icon?: Icon; count?: number }[];
  onChange: (value: T) => void;
  className?: string;
}

/** Pocas opciones, una a la vez. Por dentro son botones de opción: las flechas del teclado funcionan solas. */
export function Segments<T extends string>({ name, label, value, options, onChange, className }: SegmentsProps<T>) {
  return (
    <fieldset className={cx('flex rounded-md bg-raised p-1', className)}>
      <legend className="sr-only">{label}</legend>
      {options.map(({ value: own, label: text, icon: Glyph, count }) => (
        <label
          key={own}
          className={cx(
            'relative flex min-h-[calc(var(--control)-0.5rem)] flex-1 items-center justify-center gap-1.5 rounded-sm px-2 text-small font-semibold',
            'has-focus-visible:outline-2 has-focus-visible:outline-focus',
            'before:absolute before:inset-x-0 before:-inset-y-1',
            own === value ? 'bg-surface text-text ring-1 ring-border' : 'text-muted hover:text-text',
          )}
        >
          <input
            type="radio"
            name={name}
            value={own}
            checked={own === value}
            onChange={() => onChange(own)}
            className="sr-only"
          />
          {Glyph && <Glyph size={18} weight={own === value ? 'fill' : 'regular'} aria-hidden />}
          <span>{text}</span>
          {count !== undefined && <span className="tnum font-normal">{count}</span>}
        </label>
      ))}
    </fieldset>
  );
}
