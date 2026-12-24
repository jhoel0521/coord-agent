import { clsx } from 'clsx';
import { Check } from 'lucide-react';
import { Checkbox as Radix } from 'radix-ui';
import type { ReactNode } from 'react';

export type CheckboxProps = {
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
  disabled?: boolean;
  className?: string;
  children: ReactNode;
};

/** Casilla con su texto: toda la fila se toca. */
export function Checkbox({ checked, onCheckedChange, disabled, className, children }: CheckboxProps) {
  return (
    <Radix.Root
      checked={checked}
      onCheckedChange={(next) => onCheckedChange(next === true)}
      disabled={disabled}
      className={clsx(
        'flex min-h-11 w-full items-start gap-3 rounded-md border border-line bg-surface p-3 text-left text-sm text-ink',
        'transition-colors duration-150 motion-reduce:transition-none data-[state=checked]:!border-ink',
        'enabled:hover:bg-raised enabled:active:bg-[color-mix(in_oklab,var(--color-raised),var(--color-ink)_8%)]',
        'disabled:cursor-not-allowed disabled:opacity-50',
        className,
      )}
    >
      <span aria-hidden className="grid h-5 shrink-0 place-items-center">
        <span className={clsx('grid size-4 place-items-center rounded-sm border', checked ? 'border-ink bg-ink text-surface' : 'border-line bg-surface')}>
          <Radix.Indicator><Check className="size-3" /></Radix.Indicator>
        </span>
      </span>
      <span className="flex min-w-0 flex-1 flex-col items-start gap-1 [overflow-wrap:anywhere]">{children}</span>
    </Radix.Root>
  );
}
