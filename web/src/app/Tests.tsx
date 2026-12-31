import type { ReactNode } from 'react';
import { useState } from 'react';
import { api, messageOf } from '../lib/api';
import { refreshBoard, stationOf } from '../lib/board';
import { duration, fullWhen, memory, plural } from '../lib/format';
import { toast, toastError } from '../lib/toast';
import type { Board, Id, Lease } from '../lib/types';
import { Button } from '../ui/Button';
import { Confirm } from '../ui/Sheet';
import type { Icon } from '../ui/icons';
import { ArrowLineUpIcon, CheckCircleIcon, HourglassIcon, PlayCircleIcon, ScissorsIcon, XCircleIcon } from '../ui/icons';
import { Disclosure, Tag } from '../ui/parts';

function timeLeft(lease: Lease): string {
  const spent = lease.elapsed_s === null ? '' : `Lleva ${duration(lease.elapsed_s)}`;
  switch (lease.estimate) {
    case 'ok':
      return `${spent}. Faltan unos ${duration(lease.remaining_s ?? 0)}.`;
    case 'past':
      return `${spent}. Ya debería terminar.`;
    case 'slow':
      return `${spent}. Tarda más que todas las veces anteriores.`;
    default:
      return spent ? `${spent}. Todavía no se sabe cuánto tarda.` : 'Recién empieza.';
  }
}

const ENDED: Partial<Record<Lease['status'], { icon: Icon; tone: 'success' | 'danger' | 'normal' | 'warning'; say: string }>> = {
  finished: { icon: CheckCircleIcon, tone: 'success', say: 'Terminó' },
  killed: { icon: ScissorsIcon, tone: 'danger', say: 'Cortada' },
  cancelled: { icon: XCircleIcon, tone: 'normal', say: 'Cancelada' },
  expired: { icon: HourglassIcon, tone: 'warning', say: 'Dejó de dar señales' },
  lost: { icon: HourglassIcon, tone: 'warning', say: 'Dejó de esperar' },
};

function Row({ board, lease, state, children }: { board: Board; lease: Lease; state: ReactNode; children?: ReactNode }) {
  const station = stationOf(board, lease.station_id);
  return (
    <li className="grid gap-1 border-t border-hairline py-3 first:border-t-0">
      {state}
      <p className="font-semibold">{lease.label}</p>
      <p className="text-small text-muted">
        {station ? `${station.section} · ${station.project}` : 'Agente quitado'}
        {lease.sub && ` · ayudante ${lease.sub}`}
      </p>
      {children}
    </li>
  );
}

/** Las pruebas de una PC: en marcha, en espera y las últimas. `short` las cuenta en un renglón. */
export function Tests({ board, host, short = false }: { board: Board; host: Id; short?: boolean }) {
  const own = board.leases.filter((l) => l.host_id === host);
  const running = own.filter((l) => l.status === 'running');
  const queued = own.filter((l) => l.status === 'queued').sort((a, b) => (a.position ?? 999) - (b.position ?? 999) || a.id - b.id);
  const ended = own.filter((l) => ENDED[l.status]).sort((a, b) => (b.ended_at ?? '').localeCompare(a.ended_at ?? ''));
  const [busy, setBusy] = useState<Id | null>(null);
  const [releasing, setReleasing] = useState<Lease | null>(null);
  const [error, setError] = useState<string | null>(null);

  if (short) {
    return (
      <p>
        {running.length + queued.length === 0
          ? 'Sin pruebas ahora.'
          : [running.length && plural(running.length, 'prueba en marcha', 'pruebas en marcha'), queued.length && `${queued.length} en espera`].filter(Boolean).join(' y ')}
      </p>
    );
  }

  const act = async (lease: Lease, method: 'POST' | 'DELETE', done: string): Promise<void> => {
    setBusy(lease.id);
    try {
      await api(method, `/leases/${lease.id}/next`);
      toast(done);
    } catch (cause) {
      toastError(messageOf(cause));
    } finally {
      setBusy(null);
      void refreshBoard();
    }
  };
  const release = async (lease: Lease): Promise<void> => {
    setBusy(lease.id);
    setError(null);
    try {
      await api('DELETE', `/leases/${lease.id}`);
      setReleasing(null);
      toast(`«${lease.label}» dejó su lugar.`);
    } catch (cause) {
      setError(messageOf(cause));
    } finally {
      setBusy(null);
      void refreshBoard();
    }
  };

  return (
    <div className="grid gap-6">
      <section>
        <h3 className="font-bold">En marcha</h3>
        {running.length === 0 && <p className="text-muted">Ninguna prueba en marcha.</p>}
        <ul>
          {running.map((lease) => (
            <Row
              key={lease.id}
              board={board}
              lease={lease}
              state={
                <Tag icon={PlayCircleIcon} tone={lease.estimate === 'slow' ? 'warning' : 'info'}>
                  {timeLeft(lease)}
                </Tag>
              }
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-small">
                  {lease.used_mb !== null ? `Usa ${memory(lease.used_mb)} de los ${memory(lease.ram_mb)} que pidió` : `Pidió ${memory(lease.ram_mb)}`}
                </p>
                <Button look="quiet" className="-mr-3 ml-auto px-3" onClick={() => setReleasing(lease)}>
                  Liberar
                </Button>
              </div>
            </Row>
          ))}
        </ul>
      </section>
      <section>
        <h3 className="font-bold">En espera</h3>
        {queued.length === 0 && <p className="text-muted">Nadie espera turno.</p>}
        <ol>
          {queued.map((lease, index) => (
            <Row
              key={lease.id}
              board={board}
              lease={lease}
              state={
                <Tag icon={HourglassIcon} tone="warning">
                  {index === 0 ? 'Es la próxima' : `Lugar ${lease.position ?? index + 1}`}
                  {lease.advanced_by && ` · ${lease.advanced_by === 'person' ? 'Usted la adelantó' : 'La adelantó su agente'}`}
                </Tag>
              }
            >
              <p>{lease.reason ?? 'Espera su turno'}.</p>
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-small text-muted">Pide {memory(lease.ram_mb)}</p>
                <div className="ml-auto flex flex-wrap justify-end gap-4">
                  <Button look="quiet" className="px-3" onClick={() => setReleasing(lease)}>
                    Quitar
                  </Button>
                  {lease.advanced_by ? (
                    <Button busy={busy === lease.id} onClick={() => void act(lease, 'DELETE', `«${lease.label}» volvió a su lugar.`)}>
                      Devolver a su lugar
                    </Button>
                  ) : (
                    <Button icon={ArrowLineUpIcon} busy={busy === lease.id} onClick={() => void act(lease, 'POST', `«${lease.label}» es la próxima. Las que corren siguen.`)}>
                      Adelantar
                    </Button>
                  )}
                </div>
              </div>
            </Row>
          ))}
        </ol>
      </section>
      {ended.length > 0 && (
        <Disclosure label={`Últimas 24 horas (${ended.length})`}>
          <ul>
            {ended.slice(0, 30).map((lease) => {
              const look = ENDED[lease.status];
              const failed = lease.status === 'finished' && Boolean(lease.exit_code);
              const facts = [lease.reason, lease.peak_mb !== null && `Llegó a usar ${memory(lease.peak_mb)}`].filter(Boolean).join('. ');
              return (
                <Row
                  key={lease.id}
                  board={board}
                  lease={lease}
                  state={
                    look && (
                      <Tag icon={failed ? XCircleIcon : look.icon} tone={failed ? 'danger' : look.tone}>
                        {failed ? 'Terminó con fallas' : look.say}
                        {lease.ended_at && ` ${fullWhen(lease.ended_at)}`}
                      </Tag>
                    )
                  }
                >
                  {facts && <p className="text-small">{facts}.</p>}
                </Row>
              );
            })}
          </ul>
        </Disclosure>
      )}
      {releasing && (
        <Confirm
          title={releasing.status === 'running' ? '¿Liberar esta prueba?' : '¿Quitarla de la espera?'}
          text={
            releasing.status === 'running'
              ? `«${releasing.label}» pierde su lugar y puede entrar otra. Hágalo solo si sabe que ya no corre: si sigue, las dos usan la memoria a la vez.`
              : `«${releasing.label}» sale de la espera. Su agente tendrá que pedir turno otra vez.`
          }
          action={releasing.status === 'running' ? 'Liberar' : 'Quitar'}
          busy={busy === releasing.id}
          error={error}
          onConfirm={() => void release(releasing)}
          onClose={() => {
            setReleasing(null);
            setError(null);
          }}
        />
      )}
    </div>
  );
}
