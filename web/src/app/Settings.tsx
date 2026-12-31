import { ArrowDown, ArrowUp, X } from 'lucide-react';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { ErrorNotice } from '../components/Notice';
import { RadioGroup } from '../components/RadioGroup';
import { Select } from '../components/Select';
import { TextField } from '../components/TextField';
import { toast } from '../components/Toast';
import {
  useLogout, usePushSubscribe, usePushTest, usePushUnsubscribe, useRemoveStation, useRevokeCredential,
  useSaveProjectOrder, useSaveSettings, useUpdateHost,
} from '../lib/api';
import { formatTime, osName, timeAgo, toolName } from '../lib/format';
import { currentSubscription, pushState, subscribe, type PushState } from '../lib/push';
import type { Board, Host, Mode, Station } from '../lib/types';

export type SettingsProps = { board: Board };

export function Settings({ board }: SettingsProps) {
  const logout = useLogout();
  const stations = [...board.stations].sort((a, b) =>
    a.project.localeCompare(b.project, 'es') || a.section.localeCompare(b.section, 'es') || a.id - b.id);

  return (
    <div className="flex w-full flex-col divide-y divide-hairline">
      <h2 className="sr-only">Ajustes</h2>
      <Section title="Disponibilidad" purpose="Cuándo lo pueden avisar y cada cuánto reportan sus agentes.">
        <Availability board={board} />
      </Section>

      <Section title="Avisos" purpose="Para enterarse en este dispositivo sin tener el tablero abierto.">
        <Notifications pushKey={board.push_key} />
      </Section>

      <Section title="Orden de la cola" purpose="Los proyectos de esta lista pasan primero, de arriba abajo. Los demás van por orden de llegada. Quien lleve una hora esperando pasa adelante.">
        <ProjectOrder board={board} />
      </Section>

      <Section title="PCs" purpose="Cuánto dejan libre las pruebas y quién está conectado en cada una.">
        {board.hosts.length === 0 && <p className="text-muted">Todavía no hay ninguna PC conectada.</p>}
        <div className="flex flex-col divide-y divide-hairline">
          {board.hosts.map((host) => (
            <HostSettings key={host.id} host={host} now={board.now} stations={stations.filter((s) => s.host_id === host.id)} />
          ))}
        </div>
      </Section>

      <Section title="Sesión" purpose="Cerrar el tablero en este dispositivo.">
        {logout.isError && <ErrorNotice error={logout.error} />}
        <Button className="self-start" busy={logout.isPending} onClick={() => logout.mutate()}>Salir</Button>
      </Section>
    </div>
  );
}

// En la computadora, el nombre a la izquierda y los controles a la derecha.
function Section({ title, purpose, children }: { title: string; purpose: string; children: ReactNode }) {
  return (
    <section className="grid gap-4 py-6 first-of-type:pt-0 md:grid-cols-[minmax(0,16rem)_minmax(0,36rem)] md:gap-12">
      <div className="flex flex-col gap-1">
        <h3 className="text-base font-semibold">{title}</h3>
        <p className="text-muted">{purpose}</p>
      </div>
      <div className="flex min-w-0 flex-col gap-3">{children}</div>
    </section>
  );
}

function Availability({ board }: { board: Board }) {
  const save = useSaveSettings();
  const { clock } = board;
  // null: sin editar; así la actualización del tablero no pisa lo que se está escribiendo.
  const [from, setFrom] = useState<string | null>(null);
  const [to, setTo] = useState<string | null>(null);
  const mode = save.isPending ? save.variables.mode : clock.mode;

  const modes: { value: Mode; label: string; detail: string }[] = [
    { value: 'auto', label: 'Automática', detail: `De ${clock.quiet_from} a ${clock.quiet_to} no está disponible: los agentes reportan cada hora y no llegan avisos. El resto del día, cada 30 minutos.` },
    { value: 'away', label: 'Modo viaje', detail: 'No está disponible hasta que lo apague: reportan cada hora, no llegan avisos y al volver recibe un resumen.' },
    { value: 'available', label: 'Disponible ahora', detail: 'Está disponible también de noche, hasta que lo cambie: reportan cada 30 minutos y llegan avisos.' },
  ];

  return (
    <>
      <RadioGroup
        label="Disponibilidad"
        hideLabel
        value={mode}
        busy={save.isPending ? mode : undefined}
        options={modes}
        onValueChange={(value) => save.mutate({ mode: value, quiet_from: clock.quiet_from, quiet_to: clock.quiet_to })}
      />
      <form
        className="flex flex-wrap items-end gap-2"
        onSubmit={(event) => {
          event.preventDefault();
          save.mutate(
            { mode: clock.mode, quiet_from: from ?? clock.quiet_from, quiet_to: to ?? clock.quiet_to },
            { onSuccess: () => { setFrom(null); setTo(null); toast.success('Horario guardado.'); } },
          );
        }}
      >
        <div className="w-36">
          <TextField label="No disponible desde" type="time" required value={from ?? clock.quiet_from} onChange={(e) => setFrom(e.target.value)} />
        </div>
        <div className="w-36">
          <TextField label="Hasta" type="time" required value={to ?? clock.quiet_to} onChange={(e) => setTo(e.target.value)} />
        </div>
        <Button type="submit" busy={save.isPending} disabled={from === null && to === null}>Guardar horario</Button>
      </form>
      {save.isError && <ErrorNotice error={save.error} />}
      <p role="status" className="text-muted">
        {save.isPending ? 'Guardando…' : `Próximo reporte: ${formatTime(clock.next, board.tz, board.now)}.`}
      </p>
    </>
  );
}

const MAX_PROJECTS = 50;
type RowAction = 'up' | 'down' | 'remove';

function ProjectOrder({ board }: { board: Board }) {
  const save = useSaveProjectOrder();
  // Mientras se guarda se ve el orden pedido; si falla, vuelve el del servidor.
  const list = save.isPending ? save.variables.projects : board.settings?.project_order ?? [];
  const others = [...new Set(board.stations.map((s) => s.project))]
    .filter((project) => !list.includes(project))
    .sort((a, b) => a.localeCompare(b, 'es'));
  const root = useRef<HTMLDivElement>(null);
  const next = useRef<{ list?: string; project?: string; action: RowAction } | null>(null);

  // Al reordenar, el navegador suelta el foco: se pone de nuevo cuando la lista ya cambió.
  useEffect(() => {
    const target = next.current;
    if (!target || (target.list !== undefined && target.list !== JSON.stringify(list))) return;
    next.current = null;
    // Después de que el selector devuelva el foco a su botón.
    setTimeout(() => {
      const buttons = [...(root.current?.querySelectorAll<HTMLElement>('[data-action]') ?? [])];
      const row = buttons.filter((b) => b.dataset.project === target.project && !b.hasAttribute('disabled'));
      const element = row.find((b) => b.dataset.action === target.action) ?? row[0]
        ?? root.current?.querySelector<HTMLElement>('[role="combobox"]') ?? root.current;
      element?.focus({ preventScroll: true });
      // Para que la cabecera fija no tape la fila.
      element?.scrollIntoView({ block: 'nearest' });
    });
  });

  const change = (projects: string[], project?: string, action?: RowAction) => {
    next.current = action ? { list: JSON.stringify(projects), project, action } : null;
    save.mutate({ projects }, {
      onSuccess: () => toast.success('Orden guardado.', { id: 'orden', duration: 2500 }),
      // La lista vuelve a la del servidor y las filas se mueven otra vez.
      onError: () => {
        const inside = document.activeElement === document.body || root.current?.contains(document.activeElement);
        if (action && inside) next.current = { project, action };
      },
    });
  };

  const move = (from: number, step: -1 | 1) => {
    const to = from + step;
    const projects = [...list];
    const [project] = projects.splice(from, 1);
    projects.splice(to, 0, project!);
    // En una punta ese botón queda deshabilitado: el foco pasa al contrario.
    const action = to === 0 ? 'down' : to === projects.length - 1 ? 'up' : step < 0 ? 'up' : 'down';
    change(projects, project, action);
  };

  const remove = (index: number) => {
    const projects = list.filter((_, i) => i !== index);
    change(projects, projects[Math.min(index, projects.length - 1)], 'remove');
  };

  // Si era el último disponible, el selector desaparece: el foco va al proyecto agregado.
  const add = (project: string) => {
    const selectorLeaves = others.length <= 1 || list.length + 1 >= MAX_PROJECTS;
    change([...list, project], project, selectorLeaves ? 'up' : undefined);
  };

  const icon = 'w-11 shrink-0 scroll-mt-28 !px-0 md:w-9';

  return (
    <div ref={root} tabIndex={-1} className="flex min-w-0 flex-col gap-3">
      {list.length === 0 ? (
        <p className="text-muted">Ningún proyecto tiene prioridad.</p>
      ) : (
        <ol aria-label="Proyectos con prioridad" className="flex flex-col divide-y divide-hairline">
          {list.map((project, index) => (
            <li key={project} className="flex items-center gap-2 py-2">
              <span aria-hidden className="w-6 shrink-0 text-muted tabular-nums">{index + 1}.</span>
              <span className="min-w-0 flex-1 font-medium [overflow-wrap:anywhere]">{project}</span>
              <Button className={icon} data-project={project} data-action="up" aria-label={`Subir ${project}`} disabled={index === 0} onClick={() => move(index, -1)}>
                <ArrowUp aria-hidden className="size-4" />
              </Button>
              <Button className={icon} data-project={project} data-action="down" aria-label={`Bajar ${project}`} disabled={index === list.length - 1} onClick={() => move(index, 1)}>
                <ArrowDown aria-hidden className="size-4" />
              </Button>
              <Button variant="ghost" className={icon} data-project={project} data-action="remove" aria-label={`Quitar ${project}`} onClick={() => remove(index)}>
                <X aria-hidden className="size-4" />
              </Button>
            </li>
          ))}
        </ol>
      )}
      {others.length > 0 && list.length < MAX_PROJECTS && (
        <Select label="Agregar un proyecto" placeholder="Elija un proyecto" value="" onValueChange={add}
          options={others.map((project) => ({ value: project, label: project }))} />
      )}
      {list.length >= MAX_PROJECTS && <p className="text-muted">La lista admite hasta {MAX_PROJECTS} proyectos.</p>}
      {save.isError && <ErrorNotice error={save.error} />}
      <p role="status" className="sr-only">{save.isPending ? 'Guardando…' : ''}</p>
    </div>
  );
}

function HostSettings({ host, now, stations }: { host: Host; now: string; stations: Station[] }) {
  const update = useUpdateHost();
  const [margin, setMargin] = useState<string | null>(null);
  const [temp, setTemp] = useState<string | null>(null);

  return (
    <div className="flex flex-col gap-3 py-4 first:pt-0 last:pb-0">
      <h4 className="text-sm font-semibold [overflow-wrap:anywhere]">{host.name} <span className="font-normal text-muted">· {osName(host.os)}</span></h4>
      <form
        className="flex flex-col gap-3"
        onSubmit={(event) => {
          event.preventDefault();
          update.mutate(
            {
              id: host.id,
              margin_mb: margin === null ? host.margin_mb : Math.round(Number(margin) * 1024),
              max_temp: temp === null ? host.max_temp : Number(temp),
            },
            { onSuccess: () => { setMargin(null); setTemp(null); toast.success('Límites guardados'); } },
          );
        }}
      >
        <TextField label="Margen de RAM (GB)" type="number" inputMode="decimal" min={0} step="any" required className="!w-32"
          hint="Memoria que las pruebas dejan siempre libre."
          value={margin ?? String(Math.round((host.margin_mb / 1024) * 100) / 100)} onChange={(e) => setMargin(e.target.value)} />
        <TextField label="Límite de temperatura (°C)" type="number" inputMode="numeric" min={25} max={115} step={1} required className="!w-32"
          hint={host.temp_c === null ? 'Sin sensor: en esta PC el límite no se aplica.' : `Con la CPU a esa temperatura no empiezan pruebas. Ahora: ${host.temp_c} °C.`}
          value={temp ?? String(host.max_temp)} onChange={(e) => setTemp(e.target.value)} />
        <Button type="submit" className="self-start" busy={update.isPending} disabled={margin === null && temp === null}>
          Guardar límites
        </Button>
        {update.isError && <ErrorNotice error={update.error} />}
      </form>

      <p className="text-xs font-medium text-muted">Herramientas conectadas</p>
      {host.credentials.length === 0 && <p className="text-muted">Ninguna.</p>}
      {host.credentials.map((credential) => (
        <CredentialRow key={credential.id} id={credential.id} tool={credential.tool} host={host.name}
          used={credential.last_used_at === null ? 'Sin usar todavía' : `${credential.tool === 'monitor' ? 'Usado' : 'Usada'} ${timeAgo(credential.last_used_at, now)}`} />
      ))}

      {stations.length > 0 && <p className="text-xs font-medium text-muted">Puestos</p>}
      {stations.map((station) => (
        <StationRow key={station.id} id={station.id} name={`${station.project} · ${station.section}`} detail={toolName(station.tool)} />
      ))}
    </div>
  );
}

function CredentialRow({ id, tool, host, used }: { id: number; tool: string; host: string; used: string }) {
  const revoke = useRevokeCredential();
  const name = toolName(tool);
  const monitor = tool === 'monitor';
  return (
    <ConfirmRow
      name={name}
      detail={used}
      action="Revocar"
      title={`¿Revocar ${name} en ${host}?`}
      confirm="Sí, revocar"
      warning={monitor
        ? 'Esta PC dejará de informar sola. Sus agentes siguen igual.'
        : 'Dejará de enviar reportes y preguntas y de recibir sus respuestas. Sus pruebas correrán sin pedir turno al tablero. Para volver, habrá que conectarla y aprobarla otra vez.'}
      busy={revoke.isPending}
      error={revoke.error}
      onConfirm={() => revoke.mutate(id, { onSuccess: () => toast.success(monitor ? 'Monitor desconectado' : 'Herramienta desconectada') })}
    />
  );
}

function StationRow({ id, name, detail }: { id: number; name: string; detail: string }) {
  const remove = useRemoveStation();
  return (
    <ConfirmRow
      name={name}
      detail={detail}
      action="Quitar"
      title={`¿Quitar «${name}»?`}
      confirm="Sí, quitar"
      warning="Se borran del tablero sus tarjetas, preguntas, respuestas y reservas. Si su agente sigue trabajando, tendrá que tomar el puesto de nuevo."
      busy={remove.isPending}
      error={remove.error}
      onConfirm={() => remove.mutate(id, { onSuccess: () => toast.success('Puesto quitado') })}
    />
  );
}

type ConfirmRowProps = {
  name: string;
  detail: string;
  action: string;
  title: string;
  confirm: string;
  warning: string;
  busy: boolean;
  error: Error | null;
  onConfirm: () => void;
};

function ConfirmRow({ name, detail, action, title, confirm, warning, busy, error, onConfirm }: ConfirmRowProps) {
  const [asking, setAsking] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  // La ventana no tiene disparador propio y soltaría el foco.
  const close = () => {
    setAsking(false);
    setTimeout(() => trigger.current?.focus());
  };
  return (
    <div className="flex items-center gap-3">
      <p className="min-w-0 flex-1 [overflow-wrap:anywhere]">
        <span className="block font-medium">{name}</span>
        <span className="block text-xs text-muted">{detail}</span>
      </p>
      <Button ref={trigger} aria-label={`${action} ${name}`} onClick={() => setAsking(true)}>{action}</Button>
      <Dialog open={asking} onClose={close} title={title} description={warning}>
        {error && <ErrorNotice error={error} />}
        <div className="flex flex-wrap justify-end gap-2">
          <Button disabled={busy} onClick={close}>Cancelar</Button>
          <Button variant="danger" busy={busy} onClick={onConfirm}>{confirm}</Button>
        </div>
      </Dialog>
    </div>
  );
}

const help: Partial<Record<PushState, string>> = {
  ios: 'En iPhone o iPad, primero agregue el tablero a la pantalla de inicio: abra el botón Compartir, elija «Agregar a inicio», abra Coord desde ese ícono y active aquí los avisos.',
  unsupported: 'Este navegador no admite avisos. Abra el tablero en Chrome, Edge o Firefox actualizados.',
  blocked: 'Los avisos están bloqueados para este sitio. Toque el candado junto a la dirección, permita las notificaciones y vuelva a entrar a Ajustes.',
};

/** Qué decirle a la persona según por qué falló. */
function pushProblem(kind: 'on' | 'off', cause: unknown): string {
  const name = cause instanceof Error ? cause.name : '';
  if (name === 'ApiError') return (cause as Error).message;
  if (kind === 'on') {
    if (name === 'NotAllowedError') return help.blocked!;
    if ('brave' in navigator) return 'Brave trae los avisos bloqueados. Active «Usar servicios de Google para mensajes push» en Ajustes → Privacidad y seguridad, cierre Brave y vuelva a tocar «Activar avisos»; si sigue igual, pruebe otra red.';
    if (name === 'AbortError') return 'Esta red no deja pasar los avisos. Pruebe con los datos del celular u otro wifi; si sigue igual, abra el tablero en Chrome.';
  }
  return `El navegador no pudo ${kind === 'on' ? 'activar' : 'desactivar'} los avisos. Revise su conexión y vuelva a intentarlo.`;
}

function Notifications({ pushKey }: { pushKey: string }) {
  const register = usePushSubscribe();
  const unregister = usePushUnsubscribe();
  const test = usePushTest();
  const [state, setState] = useState<PushState | null>(null);
  const [busy, setBusy] = useState<'on' | 'off' | null>(null);
  const [error, setError] = useState('');

  const refresh = () => pushState().then(setState, () => setState('unsupported'));
  useEffect(() => { void refresh(); }, []);

  const change = async (kind: 'on' | 'off', action: () => Promise<void>) => {
    setBusy(kind);
    setError('');
    test.reset();
    try {
      await action();
    } catch (cause) {
      // El nombre técnico queda solo en la consola.
      console.warn('Avisos:', cause);
      setError(pushProblem(kind, cause));
    }
    await refresh();
    setBusy(null);
  };

  const enable = () => change('on', async () => {
    const result = await subscribe(pushKey);
    if (!result) return;
    try {
      await register.mutateAsync(result.input);
    } catch (cause) {
      // Sin registro en el servidor no debe figurar como activado.
      await result.subscription.unsubscribe();
      throw cause;
    }
  });

  const disable = () => change('off', async () => {
    const subscription = await currentSubscription();
    if (!subscription) return;
    await unregister.mutateAsync({ endpoint: subscription.endpoint });
    await subscription.unsubscribe();
  });

  // El servidor prueba la suscripción de este dispositivo, no la de la sesión.
  const sendTest = async () => {
    const subscription = await currentSubscription();
    if (!subscription) return refresh();
    test.mutate({ endpoint: subscription.endpoint }, { onSuccess: () => toast.success('Aviso de prueba enviado.') });
  };

  if (state === null) return <p className="text-muted">Revisando…</p>;
  if (help[state]) return <p>{help[state]}</p>;

  return (
    <>
      <p role="status">{state === 'on' ? 'Activados en este dispositivo.' : 'Desactivados en este dispositivo.'}</p>
      <div className="flex flex-wrap gap-2">
        {state === 'off' && (
          <Button variant="primary" busy={busy === 'on'} onClick={() => void enable()}>
            Activar avisos
          </Button>
        )}
        {state === 'on' && (
          <>
            <Button busy={test.isPending} onClick={() => void sendTest()}>
              Probar
            </Button>
            <Button busy={busy === 'off'} onClick={() => void disable()}>
              Desactivar
            </Button>
          </>
        )}
      </div>
      {error && <ErrorNotice error={error} />}
      {test.isError && <ErrorNotice error={test.error} />}
    </>
  );
}
