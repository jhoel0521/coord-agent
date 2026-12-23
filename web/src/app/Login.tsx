import { TriangleAlert } from 'lucide-react';
import { type ComponentProps, useState } from 'react';
import { Button } from '../components/Button';
import { Logo } from '../components/Logo';
import { PasswordField } from '../components/PasswordField';
import { TextField } from '../components/TextField';
import { useLogin } from '../lib/api';

export function Login() {
  const login = useLogin();
  const [missing, setMissing] = useState({ user: false, password: false });

  const clear = () => {
    setMissing({ user: false, password: false });
    if (login.isError) login.reset();
  };

  // No navega: en /activar se perdería el código.
  const submit: ComponentProps<'form'>['onSubmit'] = (event) => {
    event.preventDefault();
    if (login.isPending) return;
    // Se lee del formulario: el autocompletado del navegador no siempre avisa los cambios.
    const form = event.currentTarget;
    const data = new FormData(form);
    const user = String(data.get('username'));
    const password = String(data.get('password'));
    setMissing({ user: !user, password: !password });
    if (!user || !password) {
      login.reset();
      form.querySelector<HTMLInputElement>(`[name="${user ? 'password' : 'username'}"]`)?.focus();
      return;
    }
    // Tras el rechazo se vuelve a escribir la contraseña sin buscar el campo.
    const field = form.elements.namedItem('password') as HTMLInputElement;
    login.mutate({ user, password }, { onError: () => { field.focus(); field.select(); } });
  };

  const error = missing.user || missing.password
    ? (missing.user && missing.password ? 'Escriba su usuario y su contraseña.' : missing.user ? 'Escriba su usuario.' : 'Escriba su contraseña.')
    : login.error?.message;
  const rejected = (login.error as { status?: number } | null)?.status === 401;

  return (
    <main className="grid min-h-dvh place-items-center p-4 md:p-6">
      <div className="flex w-full max-w-[360px] flex-col gap-6">
        <header className="flex flex-col items-center gap-4 text-center">
          <h1>
            <Logo className="h-14 w-auto" />
            <span className="sr-only">: entrar</span>
          </h1>
          {/* La frase y el error comparten un lugar de alto fijo: el botón no se mueve.
              El ícono va dentro del renglón para que el error siga en el eje aunque ocupe dos. */}
          <div id="login-message" className="grid min-h-12 w-full place-items-center">
            <div role="alert" className="col-start-1 row-start-1">
              {error && (
                <p className="text-balance text-danger">
                  <TriangleAlert aria-hidden className="mr-1 inline size-4 align-[-3px]" />{error}
                </p>
              )}
            </div>
            {!error && <p className="col-start-1 row-start-1 text-muted">Vea qué hacen sus agentes y respóndales.</p>}
          </div>
        </header>
        <form noValidate onSubmit={submit} onInput={clear} className="flex flex-col gap-6">
          <div className="flex flex-col gap-4">
            <TextField
              label="Usuario"
              name="username"
              autoComplete="username"
              autoCapitalize="none"
              autoCorrect="off"
              spellCheck={false}
              required
              readOnly={login.isPending}
              invalid={missing.user || rejected}
              aria-describedby="login-message"
              className="md:!h-11"
            />
            <PasswordField
              label="Contraseña"
              name="password"
              autoComplete="current-password"
              required
              readOnly={login.isPending}
              invalid={missing.password || rejected}
              aria-describedby="login-message"
              className="md:!h-11"
            />
          </div>
          <Button type="submit" variant="primary" busy={login.isPending} className="w-full md:!min-h-11">Entrar</Button>
        </form>
      </div>
    </main>
  );
}
