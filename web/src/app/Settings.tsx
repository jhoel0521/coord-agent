import type { ReactNode } from 'react';
import { useEffect, useState } from 'react';
import { api, messageOf } from '../lib/api';
import { patchBoard, refreshBoard, stopBoard } from '../lib/board';
import { forgetEverything } from '../lib/drafts';
import { timeOf } from '../lib/format';
import { emptyOutbox } from '../lib/outbox';
import { projectsOf } from '../lib/pending';
import type { PushState } from '../lib/push';
import { disablePush, enablePush, pushState, testPush } from '../lib/push';
import { toast, toastError } from '../lib/toast';
import type { Board, Mode } from '../lib/types';
import { Button, IconButton } from '../ui/Button';
import { Confirm } from '../ui/Sheet';
import { cx } from '../ui/cx';
import { ArrowDownIcon, ArrowUpIcon, BellRingingIcon, CheckIcon, SignOutIcon, WarningIcon } from '../ui/icons';
import { Field, Notice, Tag } from '../ui/parts';
import { Screen } from './Shell';

function Block({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="grid gap-3 border-t border-hairline py-6 first:border-t-0 first:pt-0">
      <h2 className="text-title font-bold">{title}</h2>
      {children}
    </section>
  );
}

const MODES: { value: Mode; label: string; detail: string }[] = [
  { value: 'auto', label: 'Según el horario', detail: 'Sin avisos durante el descanso.' },
  { value: 'available', label: 'Disponible siempre', detail: 'Avisos a cualquier hora.' },
  { value: 'away', label: 'No molestar', detail: 'Sin avisos hasta que lo cambie. Al volver recibe un resumen.' },
];

function Availability({ board }: { board: Board }) {
  const { clock, tz } = board;
  const [from, setFrom] = useState(clock.quiet_from);
  const [to, setTo] = useState(clock.quiet_to);
  const [mode, setMode] = useState<Mode>(clock.mode);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const save = async (next: Mode, quiet_from = from, quiet_to = to): Promise<void> => {
    const previous = mode;
    setMode(next);
    setBusy(true);
    setError(null);
    try {
      await api('PUT', '/settings', { mode: next, quiet_from, quiet_to });
      patchBoard((b) => ({ ...b, clock: { ...b.clock, mode: next, quiet_from, quiet_to } }));
      toast('Disponibilidad guardada.');
      void refreshBoard();
    } catch (cause) {
      setMode(previous);
      setError(messageOf(cause));
    } finally {
      setBusy(false);
    }
  };
  const changed = from !== clock.quiet_from || to !== clock.quiet_to;
  const otherZone = tz !== Intl.DateTimeFormat().resolvedOptions().timeZone;
  return (
    <>
      <fieldset className="grid gap-2" disabled={busy}>
        <legend className="sr-only">Cuándo recibir avisos</legend>
        {MODES.map(({ value, label, detail }) => (
          <label
            key={value}
            className={cx(
              'flex min-h-control items-start gap-3 rounded-md border px-3 py-2 has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-focus',
              mode === value ? 'border-text bg-surface ring-1 ring-text' : 'border-border bg-surface hover:bg-raised',
            )}
          >
            <input type="radio" name="modo" checked={mode === value} onChange={() => void save(value, clock.quiet_from, clock.quiet_to)} className="sr-only" />
            <span aria-hidden className={cx('mt-0.5 grid size-5 shrink-0 place-items-center rounded-full border-2', mode === value ? 'border-text bg-text text-bg' : 'border-border')}>
              {mode === value && <CheckIcon size={12} weight="bold" />}
            </span>
            <span>
              <span className="block font-semibold">{label}</span>
              <span className="block text-muted">{detail}</span>
            </span>
          </label>
        ))}
      </fieldset>
      {mode === 'auto' && (
        <form
          className="grid gap-3"
          onSubmit={(event) => {
            event.preventDefault();
            void save('auto');
          }}
        >
          <div className="flex flex-wrap items-end gap-3">
            <Field type="time" required label="Descansa desde" value={from} onChange={(event) => setFrom(event.target.value)} className="min-w-32 flex-1 md:max-w-40" />
            <Field type="time" required label="Hasta" value={to} onChange={(event) => setTo(event.target.value)} className="min-w-32 flex-1 md:max-w-40" />
            <Button type="submit" busy={busy} disabled={!changed} className="max-md:w-full">
              Guardar horario
            </Button>
          </div>
          {otherZone && <p className="text-small text-muted">Es la hora de {tz.split('/').pop()?.replaceAll('_', ' ')}, no la de este dispositivo.</p>}
        </form>
      )}
      {error && (
        <Notice tone="danger" icon={WarningIcon}>
          {error}
        </Notice>
      )}
      <p className="text-muted">Próximo reporte de los agentes: {timeOf(clock.next)}.</p>
    </>
  );
}

const PUSH: Record<Exclude<PushState, 'on' | 'off'>, string> = {
  loading: 'Revisando este dispositivo…',
  unsupported: 'Este navegador no admite avisos. Pruebe con Chrome, Edge, Firefox o Safari.',
  insecure: 'Los avisos necesitan que la dirección empiece con https.',
  install: 'En iPhone, primero agregue Coord a la pantalla de inicio: toque Compartir y después «Agregar a inicio». Ábralo desde ahí y vuelva a Ajustes.',
  unconfigured: 'El servidor todavía no tiene preparados los avisos.',
  denied: 'Este navegador tiene bloqueados los avisos de Coord. Permítalos en los ajustes del sitio y vuelva aquí.',
};

function Push({ pushKey }: { pushKey: string | null }) {
  const [state, setState] = useState<PushState>('loading');
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    pushState(pushKey).then(setState, () => setState('unsupported'));
  }, [pushKey]);
  const run = async (job: () => Promise<PushState | void>, fail: string): Promise<void> => {
    setBusy(true);
    try {
      const next = await job();
      if (next) setState(next);
    } catch (cause) {
      toastError(`${fail} ${messageOf(cause)}`);
    } finally {
      setBusy(false);
    }
  };
  return (
    <>
      <p className="text-muted">Llegan por preguntas, por algo importante, por una prueba cortada y por los mensajes de sus agentes.</p>
      {state === 'on' && (
        <>
          <Tag icon={BellRingingIcon} tone="success">
            Activados en este dispositivo
          </Tag>
          <div className="flex flex-wrap gap-4">
            <Button busy={busy} onClick={() => void run(async () => (await testPush(), toast('Aviso enviado. Debería llegar enseguida.')), 'No se pudo probar.')}>
              Probar
            </Button>
            <Button look="quiet" busy={busy} onClick={() => void run(disablePush, 'No se pudieron desactivar.')}>
              Desactivar aquí
            </Button>
          </div>
        </>
      )}
      {state === 'off' && (
        <Button icon={BellRingingIcon} busy={busy} className="justify-self-start max-md:w-full" onClick={() => pushKey && void run(() => enablePush(pushKey), 'No se pudieron activar.')}>
          Activar en este dispositivo
        </Button>
      )}
      {state !== 'on' && state !== 'off' && <Notice>{PUSH[state]}</Notice>}
    </>
  );
}

function ProjectOrder({ board }: { board: Board }) {
  const projects = projectsOf(board);
  const [busy, setBusy] = useState(false);
  const move = async (from: number, to: number): Promise<void> => {
    const next = [...projects];
    const [item] = next.splice(from, 1);
    if (!item || busy) return;
    next.splice(to, 0, item);
    // Los que hoy no tienen agentes conservan su lugar al final.
    const order = [...next, ...board.settings.project_order.filter((p) => !next.includes(p))].slice(0, 50);
    setBusy(true);
    try {
      await api('PUT', '/project-order', { projects: order });
      patchBoard((b) => ({ ...b, settings: { ...b.settings, project_order: order } }));
      toast(`${item} quedó en el lugar ${to + 1}.`);
      void refreshBoard();
    } catch (cause) {
      toastError(`No se cambió el orden. ${messageOf(cause)}`);
    } finally {
      setBusy(false);
    }
  };
  return (
    <>
      <p className="text-muted">Las pruebas del primero pasan antes. También es el orden de sus chats.</p>
      <ol className="grid gap-1">
        {projects.map((project, index) => (
          <li key={project} className="flex items-center gap-2 rounded-md border border-hairline bg-surface pl-3">
            <span className="tnum w-5 text-muted">{index + 1}</span>
            <span className="min-w-0 flex-1 font-medium wrap-anywhere">{project}</span>
            <IconButton icon={ArrowUpIcon} label={`Subir ${project}`} disabled={index === 0} onClick={() => void move(index, index - 1)} className="disabled:invisible" />
            <IconButton icon={ArrowDownIcon} label={`Bajar ${project}`} disabled={index === projects.length - 1} onClick={() => void move(index, index + 1)} className="disabled:invisible" />
          </li>
        ))}
      </ol>
      {projects.length === 0 && <p>Todavía no hay proyectos.</p>}
    </>
  );
}

function SignOut() {
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const leave = async (): Promise<void> => {
    setBusy(true);
    try {
      await api('POST', '/logout');
      stopBoard();
      emptyOutbox();
      forgetEverything();
      // Se carga de nuevo para que no quede nada en la memoria de la página.
      location.assign('/entrar');
    } catch (cause) {
      setError(messageOf(cause));
      setBusy(false);
    }
  };
  return (
    <>
      <Button icon={SignOutIcon} className="justify-self-start max-md:w-full" onClick={() => setAsking(true)}>
        Salir de Coord
      </Button>
      {asking && (
        <Confirm
          title="¿Salir de Coord?"
          text="Se borra lo que estaba escribiendo en este dispositivo. Los chats no cambian, y los avisos siguen llegando si los tiene activados."
          action="Salir"
          busy={busy}
          error={error}
          onConfirm={() => void leave()}
          onClose={() => setAsking(false)}
        />
      )}
    </>
  );
}

export function Settings({ board }: { board: Board }) {
  return (
    <Screen title="Ajustes">
      <Block title="Cuándo avisarle">
        <Availability board={board} />
      </Block>
      <Block title="Avisos en este dispositivo">
        <Push pushKey={board.push_key} />
      </Block>
      <Block title="Qué proyecto va primero">
        <ProjectOrder board={board} />
      </Block>
      <Block title="Su cuenta">
        <SignOut />
      </Block>
    </Screen>
  );
}
