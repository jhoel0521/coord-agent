import { clsx } from 'clsx';
import { Check, ChevronDown, ChevronUp, LoaderCircle } from 'lucide-react';
import { Select as Radix } from 'radix-ui';
import { useId } from 'react';
import { control, Field, type FieldProps, helpId } from './Field';

export type SelectOption = { value: string; label: string; disabled?: boolean };

export type SelectProps = FieldProps & {
  value: string;
  onValueChange: (value: string) => void;
  /** Ningún `value` puede ser "" (para «todos» use, por ejemplo, "all"). */
  options: SelectOption[];
  /** La etiqueta queda solo para lectores de pantalla. */
  hideLabel?: boolean;
  disabled?: boolean;
  busy?: boolean;
  placeholder?: string;
  className?: string;
};

const arrow = 'grid h-6 place-items-center text-muted';

export function Select({ label, hint, error, value, onValueChange, options, hideLabel, disabled, busy, placeholder, className }: SelectProps) {
  const id = useId();
  return (
    <Field id={id} labelId={`${id}-label`} label={label} hideLabel={hideLabel} hint={hint} error={error}>
      <Radix.Root value={value} onValueChange={onValueChange} disabled={disabled || busy}>
        <Radix.Trigger
          id={id}
          aria-labelledby={`${id}-label ${id}-value`}
          aria-invalid={error ? true : undefined}
          aria-describedby={helpId(id, { hint, error })}
          aria-busy={busy || undefined}
          className={clsx(control, 'flex h-11 items-center justify-between gap-2 text-left !text-sm enabled:active:bg-raised data-[state=open]:border-ink md:h-9', className)}
        >
          <span id={`${id}-value`} className="min-w-0 truncate"><Radix.Value placeholder={placeholder} /></span>
          {busy
            ? <LoaderCircle aria-hidden className="size-4 shrink-0 animate-spin motion-reduce:animate-none" />
            : <ChevronDown aria-hidden className="size-4 shrink-0 text-muted" />}
        </Radix.Trigger>
        <Radix.Portal>
          <Radix.Content
            position="popper"
            sideOffset={4}
            collisionPadding={8}
            className="z-50 max-h-(--radix-select-content-available-height) max-w-[calc(100vw-16px)] min-w-(--radix-select-trigger-width) overflow-hidden rounded-md border border-hairline bg-raised text-ink shadow-lg"
          >
            <Radix.ScrollUpButton className={arrow}><ChevronUp aria-hidden className="size-4" /></Radix.ScrollUpButton>
            <Radix.Viewport className="p-1">
              {options.map((option) => (
                <Radix.Item
                  key={option.value}
                  value={option.value}
                  disabled={option.disabled}
                  className="flex min-h-11 items-center gap-2 rounded-sm px-2 text-sm -outline-offset-2 select-none data-disabled:opacity-50 data-highlighted:bg-surface data-[state=checked]:font-semibold md:min-h-8"
                >
                  <span className="min-w-0 flex-1 [overflow-wrap:anywhere]"><Radix.ItemText>{option.label}</Radix.ItemText></span>
                  <Radix.ItemIndicator><Check aria-hidden className="size-4" /></Radix.ItemIndicator>
                </Radix.Item>
              ))}
            </Radix.Viewport>
            <Radix.ScrollDownButton className={arrow}><ChevronDown aria-hidden className="size-4" /></Radix.ScrollDownButton>
          </Radix.Content>
        </Radix.Portal>
      </Radix.Root>
    </Field>
  );
}
