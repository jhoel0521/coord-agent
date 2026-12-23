import { clsx } from 'clsx';
import { type ComponentProps, type ReactNode, useId } from 'react';

type Extra = { label: string; hint?: string; error?: string };
export type TextFieldProps = Extra & ComponentProps<'input'>;
export type TextAreaProps = Extra & ComponentProps<'textarea'>;

// 16 px en el celular para que el navegador no acerque la pantalla.
const control = 'w-full rounded-md border border-line bg-surface px-3 py-2 text-base text-ink md:text-sm';

function Field({ id, label, hint, error, children }: Extra & { id: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <label htmlFor={id} className="text-xs font-medium text-muted">{label}</label>
      {children}
      {(error || hint) && (
        <p id={`${id}-help`} className={clsx('text-xs', error ? 'text-danger' : 'text-muted')}>{error || hint}</p>
      )}
    </div>
  );
}

function controlProps(id: string, { hint, error }: Extra, className?: string) {
  return {
    id,
    'aria-invalid': error ? true : undefined,
    'aria-describedby': error || hint ? `${id}-help` : undefined,
    className: clsx(control, className),
  };
}

export function TextField({ label, hint, error, className, id, ...props }: TextFieldProps) {
  const auto = useId();
  const fieldId = id ?? auto;
  return (
    <Field id={fieldId} label={label} hint={hint} error={error}>
      <input {...props} {...controlProps(fieldId, { label, hint, error }, clsx('min-h-11 md:min-h-9', className))} />
    </Field>
  );
}

export function TextArea({ label, hint, error, className, id, rows = 3, ...props }: TextAreaProps) {
  const auto = useId();
  const fieldId = id ?? auto;
  return (
    <Field id={fieldId} label={label} hint={hint} error={error}>
      <textarea rows={rows} {...props} {...controlProps(fieldId, { label, hint, error }, className)} />
    </Field>
  );
}
