import type { ButtonHTMLAttributes, ReactNode, Ref } from 'react';
import { cx } from './cx';
import type { Icon } from './icons';

type Look = 'primary' | 'plain' | 'quiet' | 'danger';

const LOOKS: Record<Look, string> = {
  primary: 'bg-action text-on-action font-semibold hover:brightness-110 active:brightness-95',
  plain: 'border border-border bg-surface font-medium hover:bg-raised',
  quiet: 'font-medium hover:bg-raised',
  danger: 'border border-danger bg-surface font-medium text-danger hover:bg-raised',
};

export const buttonClass = (look: Look, extra?: string): string =>
  cx(
    'inline-flex min-h-control items-center justify-center gap-2 rounded-md px-4 text-center leading-tight',
    'transition-[background-color,filter] duration-(--quick)',
    'disabled:border-hairline disabled:bg-raised disabled:text-muted disabled:brightness-100 aria-busy:cursor-progress',
    LOOKS[look],
    extra,
  );

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  look?: Look;
  icon?: Icon;
  /** Ocupado: no acepta otro toque y conserva su tamaño. */
  busy?: boolean;
  children: ReactNode;
  ref?: Ref<HTMLButtonElement>;
}

export function Button({ look = 'plain', icon: Glyph, busy = false, className, children, onClick, ...rest }: ButtonProps) {
  return (
    <button
      type="button"
      className={buttonClass(look, className)}
      aria-busy={busy || undefined}
      onClick={busy ? undefined : onClick}
      {...rest}
    >
      {Glyph && <Glyph size={20} aria-hidden className={cx('shrink-0', busy && 'breathe')} />}
      {children}
    </button>
  );
}

interface IconButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  icon: Icon;
  label: string;
  ref?: Ref<HTMLButtonElement>;
}

export function IconButton({ icon: Glyph, label, className, ...rest }: IconButtonProps) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      className={cx(
        'grid size-control shrink-0 place-items-center rounded-md transition-colors duration-(--quick) hover:bg-raised',
        className,
      )}
      {...rest}
    >
      <Glyph size={24} aria-hidden />
    </button>
  );
}
