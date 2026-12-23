import { clsx } from 'clsx';
import { Eye, EyeOff } from 'lucide-react';
import { useState } from 'react';
import { Button } from './Button';
import { TextField, type TextFieldProps } from './TextField';

export type PasswordFieldProps = Omit<TextFieldProps, 'type' | 'trailing'>;

export function PasswordField({ className, disabled, ...props }: PasswordFieldProps) {
  const [shown, setShown] = useState(false);
  const Icon = shown ? EyeOff : Eye;
  return (
    <TextField
      {...props}
      disabled={disabled}
      type={shown ? 'text' : 'password'}
      autoCapitalize="none"
      autoCorrect="off"
      spellCheck={false}
      className={clsx('[&::-ms-reveal]:hidden', className)}
      trailing={(
        <Button
          variant="ghost"
          disabled={disabled}
          aria-label={shown ? 'Ocultar la contraseña' : 'Ver la contraseña'}
          onClick={() => setShown(!shown)}
          className="!min-h-0 w-11 !px-0 !text-muted enabled:hover:!text-ink md:w-9"
        >
          <Icon aria-hidden className="size-4" />
        </Button>
      )}
    />
  );
}
