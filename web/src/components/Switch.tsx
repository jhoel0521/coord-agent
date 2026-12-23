import { clsx } from 'clsx';
import { Check, LoaderCircle } from 'lucide-react';
import { Switch as Radix } from 'radix-ui';
import { useId } from 'react';
import { ErrorText, type FieldProps, helpId } from './Field';

export type SwitchProps = FieldProps & {
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
  disabled?: boolean;
  busy?: boolean;
};

export function Switch({ label, hint, error, checked, onCheckedChange, disabled, busy }: SwitchProps) {
  const id = useId();
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <div className="flex min-h-11 items-center justify-between gap-3 md:min-h-9">
        <label htmlFor={id} className="min-w-0 text-sm font-medium">{label}</label>
        <Radix.Root
          id={id}
          checked={checked}
          onCheckedChange={onCheckedChange}
          disabled={disabled || busy}
          aria-busy={busy || undefined}
          aria-invalid={error ? true : undefined}
          aria-describedby={helpId(id, { hint, error })}
          // El ::before agranda el área que se toca hasta 44 px.
          className={clsx(
            'relative h-6 w-11 shrink-0 rounded-full border bg-raised transition-colors duration-150 before:absolute before:-inset-x-1 before:-inset-y-2.5 motion-reduce:transition-none',
            'data-[state=checked]:bg-ink',
            error ? 'border-danger data-[state=checked]:border-danger' : 'border-line enabled:hover:border-muted data-[state=checked]:border-ink',
            busy ? 'cursor-progress' : 'disabled:cursor-not-allowed disabled:opacity-50',
          )}
        >
          <Radix.Thumb className="grid size-4.5 translate-x-0.5 place-items-center rounded-full bg-muted text-ink transition-transform duration-150 data-[state=checked]:translate-x-5.5 data-[state=checked]:bg-surface motion-reduce:transition-none">
            {busy
              ? <LoaderCircle aria-hidden className="size-3 animate-spin motion-reduce:animate-none" />
              : checked && <Check aria-hidden className="size-3" />}
          </Radix.Thumb>
        </Radix.Root>
      </div>
      {error
        ? <ErrorText id={`${id}-help`}>{error}</ErrorText>
        : hint && <p id={`${id}-help`} className="text-xs text-muted">{hint}</p>}
    </div>
  );
}
