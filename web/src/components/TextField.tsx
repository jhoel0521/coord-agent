import { clsx } from 'clsx';
import { type ComponentProps, type ReactNode, useId } from 'react';
import { control, Field, type FieldProps, helpId } from './Field';

type Extra = FieldProps & {
  /** Marca el campo con error sin mensaje propio (el mensaje está en otra parte). */
  invalid?: boolean;
};
export type TextFieldProps = Extra & ComponentProps<'input'> & {
  /** Control dentro del campo, a la derecha. */
  trailing?: ReactNode;
};
export type TextAreaProps = Extra & ComponentProps<'textarea'>;

function aria(id: string, extra: Extra, describedBy?: string) {
  return {
    'aria-invalid': extra.error || extra.invalid ? true : undefined,
    'aria-describedby': clsx(helpId(id, extra), describedBy) || undefined,
  };
}

export function TextField({ label, hint, error, invalid, trailing, className, id, 'aria-describedby': describedBy, ...props }: TextFieldProps) {
  const auto = useId();
  const fieldId = id ?? auto;
  const input = (
    <input
      {...props}
      id={fieldId}
      {...aria(fieldId, { label, hint, error, invalid }, describedBy)}
      className={clsx(control, 'h-11 read-only:bg-raised md:h-9', !!trailing && 'pr-12 md:pr-10', className)}
    />
  );
  return (
    <Field id={fieldId} label={label} hint={hint} error={error}>
      {trailing
        ? <div className="relative">{input}<span className="absolute inset-y-0 right-0 flex">{trailing}</span></div>
        : input}
    </Field>
  );
}

export function TextArea({ label, hint, error, invalid, className, id, rows = 3, 'aria-describedby': describedBy, ...props }: TextAreaProps) {
  const auto = useId();
  const fieldId = id ?? auto;
  return (
    <Field id={fieldId} label={label} hint={hint} error={error}>
      <textarea
        rows={rows}
        {...props}
        id={fieldId}
        {...aria(fieldId, { label, hint, error, invalid }, describedBy)}
        className={clsx(control, 'py-2 read-only:bg-raised', className)}
      />
    </Field>
  );
}
