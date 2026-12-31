import { useEffect, useState } from 'react';
import { ApiError, api, messageOf } from '../lib/api';
import { fullWhen, systemName, toolName } from '../lib/format';
import { Link, go } from '../lib/router';
import type { LoginRequest } from '../lib/types';
import { Door } from '../ui/Door';
import { Button, buttonClass } from '../ui/Button';
import { CheckCircleIcon, WarningIcon, XCircleIcon } from '../ui/icons';
import { Field, Notice, Skeleton } from '../ui/parts';

const home = (
  <Link href="/" className={buttonClass('plain')}>
    Ir a «Para usted»
  </Link>
);

function TypeCode({ error }: { error?: string }) {
  const [code, setCode] = useState('');
  return (
    <Door title="Aprobar una PC">
      <form
        className="grid gap-5"
        onSubmit={(event) => {
          event.preventDefault();
          if (code.trim()) go(`/activar?codigo=${encodeURIComponent(code.trim().toUpperCase())}`, { replace: true });
        }}
      >
        <Field label="Código que muestra la terminal" autoComplete="off" autoCapitalize="characters" spellCheck={false} placeholder="ABCD-2345" value={code} onChange={(event) => setCode(event.target.value)} error={error} />
        <Button type="submit" look="primary" disabled={!code.trim()}>
          Buscar
        </Button>
      </form>
      {home}
    </Door>
  );
}

export function Activate({ code }: { code: string }) {
  const [request, setRequest] = useState<LoginRequest | null>(null);
  const [error, setError] = useState<ApiError | null>(null);
  const [turn, setTurn] = useState(0);
  const [busy, setBusy] = useState<'approve' | 'reject' | null>(null);
  const [answered, setAnswered] = useState<'approved' | 'rejected' | null>(null);
  const [failed, setFailed] = useState<string | null>(null);

  useEffect(() => {
    if (!code) return;
    let alive = true;
    setRequest(null);
    setError(null);
    api<LoginRequest>('GET', `/logins/${encodeURIComponent(code)}`).then(
      (r) => alive && setRequest(r),
      (cause: unknown) => {
        if (!alive) return;
        const known = cause instanceof ApiError ? cause : new ApiError(0, messageOf(cause));
        if (known.status === 401) go(`/entrar?volver=${encodeURIComponent(`/activar?codigo=${code}`)}`, { replace: true });
        else setError(known);
      },
    );
    return () => {
      alive = false;
    };
  }, [code, turn]);

  if (!code) return <TypeCode />;
  if (error?.status === 404) return <TypeCode error={error.message} />;
  if (error) {
    return (
      <Door title="No se puede aprobar">
        <Notice tone="warning" icon={WarningIcon}>
          {messageOf(error)}
        </Notice>
        {error.offline ? <Button onClick={() => setTurn(turn + 1)}>Intentar de nuevo</Button> : home}
      </Door>
    );
  }
  if (!request) {
    return (
      <Door title="Aprobar una PC">
        <Skeleton rows={2} />
      </Door>
    );
  }
  const tool = toolName(request.tool);
  if (answered) {
    return (
      <Door title={answered === 'approved' ? 'PC aprobada' : 'Pedido rechazado'}>
        <p className="flex gap-3">
          {answered === 'approved' ? (
            <CheckCircleIcon size={24} weight="fill" aria-hidden className="depart shrink-0 text-success" />
          ) : (
            <XCircleIcon size={24} weight="fill" aria-hidden className="shrink-0 text-danger" />
          )}
          {answered === 'approved' ? `${tool} ya está conectado en ${request.host_name}. Puede volver a la terminal.` : `${tool} no quedó conectado en ${request.host_name}.`}
        </p>
        {home}
      </Door>
    );
  }

  const answer = async (approve: boolean): Promise<void> => {
    if (busy) return;
    setBusy(approve ? 'approve' : 'reject');
    setFailed(null);
    try {
      await api('POST', `/logins/${encodeURIComponent(code)}`, { approve });
      setAnswered(approve ? 'approved' : 'rejected');
    } catch (cause) {
      setFailed(messageOf(cause));
    } finally {
      setBusy(null);
    }
  };

  return (
    <Door title="¿Conectar esta PC?">
      <p>Apruebe solo si usted lo pidió y la terminal muestra este mismo código.</p>
      <p className="rounded-lg bg-raised py-4 text-center text-display font-bold tracking-widest select-all">{code.toUpperCase()}</p>
      <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-2">
        <dt className="text-muted">PC</dt>
        <dd className="font-semibold">{request.host_name}</dd>
        <dt className="text-muted">Sistema</dt>
        <dd>{systemName(request.os)}</dd>
        <dt className="text-muted">Herramienta</dt>
        <dd>
          {tool}
          {request.profile && ` · ${request.profile}`}
        </dd>
        {request.created_at && (
          <>
            <dt className="text-muted">Lo pidió</dt>
            <dd>{fullWhen(request.created_at)}</dd>
          </>
        )}
      </dl>
      {request.pc === 'name_taken' && (
        <Notice tone="danger" icon={WarningIcon}>
          <p className="font-semibold">Ya tiene otra PC con ese nombre</p>
          <p>Esta es distinta. Si no la reconoce, rechácela.</p>
        </Notice>
      )}
      {request.pc === 'known' && <p className="text-muted">Esta PC ya está en Coord. Se suma otra herramienta.</p>}
      {request.pc === 'new' && <p className="text-muted">Es una PC nueva en Coord.</p>}
      {failed && (
        <Notice tone="danger" icon={WarningIcon}>
          {failed}
        </Notice>
      )}
      <div className="flex flex-wrap gap-4">
        <Button busy={busy === 'reject'} disabled={busy !== null} onClick={() => void answer(false)} className="flex-1">
          Rechazar
        </Button>
        <Button look="primary" busy={busy === 'approve'} disabled={busy !== null} onClick={() => void answer(true)} className="flex-1">
          Aprobar
        </Button>
      </div>
    </Door>
  );
}
