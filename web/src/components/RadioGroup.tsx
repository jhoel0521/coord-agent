import { clsx } from 'clsx';
import { LoaderCircle } from 'lucide-react';
import { RadioGroup as Radix } from 'radix-ui';
import { useId } from 'react';
import { ErrorText } from './Field';

export type RadioOption<T extends string = string> = { value: T; label: string; detail?: string; disabled?: boolean };

export type RadioGroupProps<T extends string> = {
  label: string;
  hideLabel?: boolean;
  value: T;
  onValueChange: (value: T) => void;
  options: RadioOption<T>[];
  disabled?: boolean;
  /** La opción que se está guardando. */
  busy?: T;
  error?: string;
};

/** Una opción entre varias, cada una con su explicación. */
export function RadioGroup<T extends string>({ label, hideLabel, value, onValueChange, options, disabled, busy, error }: RadioGroupProps<T>) {
  const id = useId();
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <span id={id} className={hideLabel ? 'sr-only' : 'text-xs font-medium text-muted'}>{label}</span>
      <Radix.Root
        value={value}
        onValueChange={(next) => onValueChange(next as T)}
        disabled={disabled || busy !== undefined}
        aria-labelledby={id}
        aria-invalid={error ? true : undefined}
        aria-describedby={error ? `${id}-help` : undefined}
        className="flex flex-col gap-2"
      >
        {options.map((option) => (
          <Radix.Item
            key={option.value}
            value={option.value}
            disabled={option.disabled}
            aria-busy={busy === option.value || undefined}
            className={clsx(
              'group flex min-h-11 w-full items-start gap-3 rounded-md border bg-surface p-3 text-left transition-colors duration-150 motion-reduce:transition-none',
              'enabled:hover:bg-raised enabled:active:bg-[color-mix(in_oklab,var(--color-raised),var(--color-ink)_8%)]',
              // Excluyentes: con error, también la elegida va en rojo.
              error ? 'border-danger' : 'border-line data-[state=checked]:border-ink',
              busy !== undefined ? 'cursor-progress' : 'disabled:cursor-not-allowed disabled:opacity-50',
            )}
          >
            <span aria-hidden className="grid h-5 place-items-center">
              <span className="grid size-4 shrink-0 place-items-center rounded-full border border-line group-data-[state=checked]:border-ink">
                {busy === option.value
                  ? <LoaderCircle className="size-4 animate-spin bg-surface motion-reduce:animate-none" />
                  : <Radix.Indicator className="size-2 rounded-full bg-ink" />}
              </span>
            </span>
            <span className="flex min-w-0 flex-col gap-1">
              <span className="text-sm leading-5 font-semibold">{option.label}</span>
              {option.detail && <span className="text-xs text-muted">{option.detail}</span>}
            </span>
          </Radix.Item>
        ))}
      </Radix.Root>
      {error && <ErrorText id={`${id}-help`}>{error}</ErrorText>}
    </div>
  );
}
