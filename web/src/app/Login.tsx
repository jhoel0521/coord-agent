import { useEffect, useRef, useState } from 'react';
import { ApiError, api, messageOf } from '../lib/api';
import { boardStore } from '../lib/board';
import { go } from '../lib/router';
import { Button, IconButton } from '../ui/Button';
import { Door } from '../ui/Door';
import { EyeIcon, EyeSlashIcon, WarningCircleIcon } from '../ui/icons';
import { Field, Notice } from '../ui/parts';

export function Login({ next }: { next: string }) {
  const [user, setUser] = useState('');
  const [password, setPassword] = useState('');
  const [shown, setShown] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const form = useRef<HTMLFormElement>(null);

  useEffect(() => {
    // Quien ya entró no necesita esta página. Si falla, igual se puede intentar entrar.
    api<{ logged_in: boolean }>('GET', '/session').then(
      (s) => s.logged_in && enter(),
      () => {},
    );
    function enter(): void {
      boardStore.set((s) => ({ ...s, signedOut: false }));
      go(next, { replace: true });
    }
  }, [next]);

  const submit = async (): Promise<void> => {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      await api('POST', '/login', { user: user.trim(), password });
      boardStore.set((s) => ({ ...s, signedOut: false }));
      go(next, { replace: true });
    } catch (cause) {
      setError(messageOf(cause));
      setBusy(false);
      if (cause instanceof ApiError && cause.status === 401) form.current?.querySelector<HTMLInputElement>('[name=password]')?.select();
    }
  };

  return (
    <Door title="Entre a su cuenta" leaving={busy}>
        <form
          ref={form}
          className="grid gap-5"
          onSubmit={(event) => {
            event.preventDefault();
            void submit();
          }}
        >
          <Field label="Usuario" name="username" autoComplete="username" autoCapitalize="none" spellCheck={false} required value={user} onChange={(event) => setUser(event.target.value)} />
          <Field
            label="Contraseña"
            name="password"
            type={shown ? 'text' : 'password'}
            autoComplete="current-password"
            required
            value={password}
            onChange={(event) => setPassword(event.target.value)}
            after={<IconButton icon={shown ? EyeSlashIcon : EyeIcon} label={shown ? 'Ocultar la contraseña' : 'Mostrar la contraseña'} onClick={() => setShown(!shown)} />}
          />
          {error && (
            <Notice tone="danger" icon={WarningCircleIcon}>
              {error}
            </Notice>
          )}
          <Button type="submit" look="primary" busy={busy}>
            {busy ? 'Entrando…' : 'Entrar'}
          </Button>
        </form>
    </Door>
  );
}
