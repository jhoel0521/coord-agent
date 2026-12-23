import { clsx } from 'clsx';
import { LoaderCircle } from 'lucide-react';
import type { ComponentProps } from 'react';

const variants = {
  // El acento es solo para lo que la persona tiene que hacer (DESIGN.md).
  primary: 'border-transparent bg-accent font-semibold text-on-accent hover:opacity-90',
  secondary: 'border-line bg-surface text-ink hover:bg-raised',
  ghost: 'border-transparent text-ink hover:bg-raised',
  danger: 'border-danger bg-surface text-danger hover:bg-raised',
};

export type ButtonProps = ComponentProps<'button'> & {
  variant?: keyof typeof variants;
  busy?: boolean;
};

export function Button({ variant = 'secondary', busy = false, className, children, disabled, type = 'button', ...props }: ButtonProps) {
  return (
    <button
      type={type}
      disabled={disabled || busy}
      aria-busy={busy || undefined}
      className={clsx(
        'inline-flex min-h-11 items-center justify-center gap-2 rounded-md border px-3 py-1.5 text-sm font-medium md:min-h-9',
        'disabled:cursor-default disabled:opacity-60',
        variants[variant],
        className,
      )}
      {...props}
    >
      {busy && <LoaderCircle aria-hidden className="size-4 animate-spin motion-reduce:animate-none" />}
      {children}
    </button>
  );
}
