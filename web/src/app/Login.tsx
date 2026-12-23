import { type ComponentProps, useState } from 'react';
import { Button } from '../components/Button';
import { ErrorNotice } from '../components/Notice';
import { TextField } from '../components/TextField';
import { useLogin } from '../lib/api';

export function Login() {
  const login = useLogin();
  const [user, setUser] = useState('');
  const [password, setPassword] = useState('');

  // No navega: en /activar se perdería el código.
  const submit: ComponentProps<'form'>['onSubmit'] = (event) => {
    event.preventDefault();
    login.mutate({ user, password });
  };

  return (
    <main className="mx-auto flex min-h-dvh max-w-sm flex-col justify-center gap-6 p-4">
      <img src="/simbolo.svg" alt="" className="h-12 w-auto self-start" />
      <h1 className="text-xl font-semibold">Entrar a Coord</h1>
      <form onSubmit={submit} className="flex flex-col gap-3">
        <TextField label="Usuario" name="username" autoComplete="username" autoCapitalize="none" required value={user} onChange={(e) => setUser(e.target.value)} />
        <TextField label="Contraseña" name="password" type="password" autoComplete="current-password" required value={password} onChange={(e) => setPassword(e.target.value)} />
        {login.isError && <ErrorNotice error={login.error} />}
        <Button type="submit" variant="primary" busy={login.isPending}>Entrar</Button>
      </form>
    </main>
  );
}
