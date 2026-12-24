import { clsx } from 'clsx';
import { CircleCheck, CircleX, TriangleAlert } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { Button, buttonClass } from '../components/Button';
import { Logo } from '../components/Logo';
import { ErrorNotice } from '../components/Notice';
import { Loading, Skeleton } from '../components/Skeleton';
import { TextField } from '../components/TextField';
import { ApiError, useLoginRequest, useResolveLogin } from '../lib/api';
import { osName, toolName } from '../lib/format';

export type ActivateProps = { code: string };

/** "wxyz 2345" → "WXYZ-2345" */
function normalize(value: string): string {
  const clean = value.toUpperCase().replace(/[^A-Z0-9]/g, '');
  return clean.length === 8 ? `${clean.slice(0, 4)}-${clean.slice(4)}` : clean;
}

// Un código que no existe, ya se usó o venció no mejora reintentando.
const isFinal = (error: Error | null) => error instanceof ApiError && [404, 409, 410].includes(error.status);

function boardAddress() {
  return new URLSearchParams(location.search).has('demo') ? '/?demo' : '/';
}

// Todo sobre un solo eje central, igual que la entrada.
function Page({ title, children }: { title: string; children: ReactNode }) {
  return (
    <main className="grid min-h-dvh place-items-center p-4 md:p-6">
      <div className="flex w-full max-w-[360px] flex-col gap-6 text-center">
        <header className="flex flex-col items-center gap-4">
          <Logo className="h-14 w-auto" />
          <h1 className="text-xl font-semibold">{title}</h1>
        </header>
        <div className="flex flex-col gap-4">{children}</div>
      </div>
    </main>
  );
}

function CodeForm({ onCode }: { onCode: (code: string) => void }) {
  const [value, setValue] = useState('');
  return (
    <form
      className="flex flex-col gap-3"
      onSubmit={(event) => {
        event.preventDefault();
        if (normalize(value)) onCode(normalize(value));
      }}
    >
      <TextField
        label="Código que muestra la terminal"
        value={value}
        required
        autoCapitalize="characters"
        autoCorrect="off"
        spellCheck={false}
        maxLength={20}
        className="text-center font-mono uppercase md:!h-11"
        onChange={(event) => setValue(event.target.value)}
      />
      <Button type="submit" variant="primary" className="w-full md:!min-h-11">Continuar</Button>
    </form>
  );
}

export function Activate({ code }: ActivateProps) {
  const [current, setCurrent] = useState(() => normalize(code));

  const change = (next: string) => {
    const url = new URL(location.href);
    url.searchParams.set('codigo', next);
    history.replaceState(null, '', url);
    setCurrent(next);
  };

  if (!current) {
    return (
      <Page title="Conectar una PC">
        <CodeForm onCode={change} />
      </Page>
    );
  }
  return <Request key={current} code={current} onCode={change} />;
}

function Request({ code, onCode }: { code: string; onCode: (code: string) => void }) {
  const request = useLoginRequest(code);
  const resolve = useResolveLogin();
  const approve = resolve.variables?.approve;

  // El resultado manda: si la consulta se repite, el código ya figura usado.
  if (resolve.isSuccess) {
    const Icon = approve ? CircleCheck : CircleX;
    return (
      <Page title={approve ? 'Conexión aprobada' : 'Conexión rechazada'}>
        <p role="status" className="flex flex-col items-center gap-2">
          <Icon aria-hidden className={clsx('size-5 shrink-0', approve ? 'text-ok' : 'text-danger')} />
          {approve ? 'Listo: puede volver a la terminal.' : 'Listo: esa PC no quedó conectada. La terminal se lo dirá.'}
        </p>
        <a href={boardAddress()} className={buttonClass('secondary', 'w-full md:!min-h-11')}>Ir al tablero</a>
      </Page>
    );
  }

  const final = isFinal(resolve.error) ? resolve.error : isFinal(request.error) ? request.error : null;
  if (final) {
    return (
      <Page title="Este código no sirve">
        {/* Centrado, sobre el mismo eje: el aviso común alinea a la izquierda. */}
        <p role="alert" className="text-balance text-danger [overflow-wrap:anywhere]">
          <TriangleAlert aria-hidden className="mr-1 inline size-4 align-[-3px]" />{final.message}
        </p>
        <p className="text-muted">Vuelva a correr el comando de conexión en la terminal y use el código nuevo.</p>
        <CodeForm onCode={onCode} />
      </Page>
    );
  }

  const data = request.data;
  if (!data) {
    return (
      <Page title="Conectar una PC">
        {request.isError && !request.isFetching
          ? <ErrorNotice centered error={request.error} onRetry={() => void request.refetch()} />
          : (
            <Loading>
              <Skeleton className="h-20 w-full" />
              <Skeleton className="h-48 w-full" />
              <Skeleton className="h-11 w-full" />
            </Loading>
          )}
      </Page>
    );
  }

  const rows = [
    ['PC', data.host_name],
    ['Sistema', osName(data.os)],
    ['Herramienta', toolName(data.tool)],
    ['Perfil', data.profile ?? 'Sin indicar'],
  ];
  const answer = (value: boolean) => resolve.mutate({ code, approve: value });

  return (
    <Page title="Conectar una PC">
      <div className="rounded-lg border border-hairline bg-surface px-4">
        <div className="py-4">
          <p className="font-mono text-2xl font-semibold tracking-wider break-all">{code}</p>
          <p className="text-muted">Compare que sea igual al de la terminal.</p>
        </div>
        <dl className="divide-y divide-hairline border-t border-hairline">
          {rows.map(([term, value]) => (
            <div key={term} className="flex justify-between gap-3 py-2">
              <dt className="text-muted">{term}</dt>
              <dd className="min-w-0 text-right font-medium [overflow-wrap:anywhere]">{value}</dd>
            </div>
          ))}
        </dl>
      </div>

      {data.pc !== 'known' && (
        <p role="alert" className="text-balance text-warn [overflow-wrap:anywhere]">
          <TriangleAlert aria-hidden className="mr-1 inline size-4 align-[-3px]" />
          {data.pc === 'new'
            ? <><strong>PC nueva.</strong> Nunca se había conectado a su tablero.</>
            : <><strong>Otra PC ya usa el nombre «{data.host_name}».</strong> Esta es distinta y, si la aprueba, quedará aparte. Si no sabe cuál es, rechace.</>}
        </p>
      )}

      <p className="text-muted">Apruebe solo si usted, o un agente suyo, acaba de pedir esta conexión.</p>
      {resolve.isError && <ErrorNotice centered error={resolve.error} />}
      <Button variant="primary" className="w-full md:!min-h-11" busy={resolve.isPending && approve === true} disabled={resolve.isPending} onClick={() => answer(true)}>
        Aprobar
      </Button>
      <Button variant="danger" className="w-full md:!min-h-11" busy={resolve.isPending && approve === false} disabled={resolve.isPending} onClick={() => answer(false)}>
        Rechazar
      </Button>
    </Page>
  );
}
