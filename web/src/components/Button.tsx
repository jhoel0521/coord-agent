import { clsx } from 'clsx';
import { LoaderCircle } from 'lucide-react';
import type { ComponentProps } from 'react';

// Misma altura, radio y borde en todos los controles (ver TextField y Select).
const box = 'relative inline-flex min-h-11 items-center justify-center gap-2 rounded-md border px-3 py-1 text-sm font-medium md:min-h-9';

const variants = {
  // El acento es solo para lo que la persona tiene que hacer (DESIGN.md).
  primary: clsx(box, 'border-transparent bg-accent font-semibold text-on-accent',
    'not-disabled:hover:bg-[color-mix(in_oklab,var(--color-accent),var(--color-ink)_14%)]',
    'not-disabled:active:bg-[color-mix(in_oklab,var(--color-accent),var(--color-ink)_26%)]'),
  secondary: clsx(box, 'border-line bg-surface text-ink not-disabled:hover:border-muted not-disabled:hover:bg-raised not-disabled:active:bg-[color-mix(in_oklab,var(--color-raised),var(--color-ink)_8%)]'),
  ghost: clsx(box, 'border-transparent text-ink not-disabled:hover:bg-raised not-disabled:active:bg-[color-mix(in_oklab,var(--color-raised),var(--color-ink)_8%)]'),
  danger: clsx(box, 'border-danger bg-surface text-danger not-disabled:hover:bg-[color-mix(in_oklab,var(--color-surface),var(--color-danger)_10%)] not-disabled:active:bg-[color-mix(in_oklab,var(--color-surface),var(--color-danger)_18%)]'),
  // Texto que actúa como enlace («Ver más»).
  link: 'relative inline-flex min-h-11 items-center gap-1 rounded-sm text-xs font-medium underline decoration-line underline-offset-4 not-disabled:hover:decoration-current not-disabled:active:text-muted md:min-h-6',
  // Sin forma propia: filas y títulos que se tocan enteros. El aspecto va en `className`.
  plain: 'relative flex min-h-11 w-full items-center gap-2 rounded-md text-left not-disabled:hover:bg-raised not-disabled:active:bg-[color-mix(in_oklab,var(--color-raised),var(--color-ink)_8%)]',
};

export type ButtonVariant = keyof typeof variants;

/** El aspecto de un botón, para un `<a>`. */
export function buttonClass(variant: ButtonVariant = 'secondary', className?: string) {
  return clsx(variants[variant], className);
}

export type ButtonProps = ComponentProps<'button'> & {
  variant?: ButtonVariant;
  busy?: boolean;
};

export function Button({ variant = 'secondary', busy = false, className, children, disabled, type = 'button', ...props }: ButtonProps) {
  return (
    <button
      type={type}
      disabled={disabled || busy}
      aria-busy={busy || undefined}
      className={clsx(
        variants[variant],
        'transition-colors duration-150 motion-reduce:transition-none',
        // Cargando: el contenido sigue ocupando su lugar (el ancho no cambia) y el giro va encima.
        busy
          ? 'cursor-progress [&>*:not([data-spinner])]:opacity-0 !text-transparent'
          : 'disabled:cursor-not-allowed disabled:opacity-50',
        className,
      )}
      {...props}
    >
      {children}
      {busy && (
        <span data-spinner aria-hidden className={clsx('absolute inset-0 grid place-items-center', variant === 'primary' ? 'text-on-accent' : variant === 'danger' ? 'text-danger' : 'text-ink')}>
          <LoaderCircle className="size-4 animate-spin motion-reduce:animate-none" />
        </span>
      )}
    </button>
  );
}
