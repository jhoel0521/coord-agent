import { useEffect, useRef, useState } from 'react';
import { api, messageOf } from '../lib/api';
import { patchBoard, refreshBoard } from '../lib/board';
import { ago, gigas, memory, percent, plural, systemName, toolName } from '../lib/format';
import { Link, go, goBack, useScrollMemory } from '../lib/router';
import { toast } from '../lib/toast';
import type { Board, Credential, Host, HostDetail, Id, Program } from '../lib/types';
import { Button, IconButton } from '../ui/Button';
import { Confirm } from '../ui/Sheet';
import { cx } from '../ui/cx';
import { ArrowLeftIcon, HardDriveIcon, WarningIcon } from '../ui/icons';
import { Disclosure, Empty, Field, Notice, Skeleton } from '../ui/parts';
import { ConnectHelp } from './Chats';
import { Readings, isOld } from './Readings';
import { Header, Offline, Shortcuts } from './Shell';
import { Tests } from './Tests';

function HostRow({ board, host, current }: { board: Board; host: Host; current: boolean }) {
  return (
    <Link
      href={`/pcs/${host.id}`}
      aria-current={current ? 'page' : undefined}
      className={cx('grid gap-3 rounded-lg border bg-surface p-4 focus-visible:outline-offset-0', current ? 'border-text' : 'border-hairline hover:border-border')}
    >
      <span className="flex flex-wrap items-baseline gap-x-3">
        <span className="text-title font-bold wrap-anywhere">{host.name}</span>
        <span className="text-small text-muted">{systemName(host.os)}</span>
      </span>
      <Readings host={host} />
      <span className="border-t border-hairline pt-3">
        <Tests board={board} host={host.id} short />
      </span>
    </Link>
  );
}

const GROUPS: { id: Program['group']; title: string }[] = [
  { id: 'tests', title: 'Pruebas' },
  { id: 'agents', title: 'Agentes' },
  { id: 'apps', title: 'Programas' },
  { id: 'system', title: 'Sistema' },
];

function Programs({ host }: { host: Host }) {
  const [detail, setDetail] = useState<HostDetail | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let alive = true;
    // Pedirlo cada 5 segundos le avisa al monitor que alguien mira.
    const load = async (): Promise<void> => {
      clearTimeout(timer);
      if (document.hidden) return;
      try {
        const next = await api<HostDetail>('GET', `/hosts/${host.id}`);
        if (alive) {
          setDetail(next);
          setError(null);
        }
      } catch (cause) {
        if (alive) setError(messageOf(cause));
      }
      if (alive) timer = setTimeout(() => void load(), 5_000);
    };
    void load();
    const onVisible = (): void => void load();
    document.addEventListener('visibilitychange', onVisible);
    return () => {
      alive = false;
      clearTimeout(timer);
      document.removeEventListener('visibilitychange', onVisible);
    };
  }, [host.id]);

  if (!detail) return error ? <p className="text-muted">{error}</p> : <Skeleton rows={2} />;
  if (!detail.monitor) {
    return (
      <div className="grid gap-2">
        <p>Esta PC no tiene el monitor, así que no se sabe qué programas usan la memoria.</p>
        {host.os === 'linux' ? (
          <p>
            Para activarlo, corra ahí <code className="rounded-sm bg-raised px-1.5 py-0.5 font-sans select-all">~/.coord/bin/coord monitor install</code>
          </p>
        ) : (
          <p className="text-muted">Por ahora el monitor funciona solo en Linux.</p>
        )}
      </div>
    );
  }
  if (!detail.tasks.length) return <p className="text-muted">{detail.tasks_at ? `El monitor no manda datos desde ${ago(detail.tasks_at)}.` : 'El monitor todavía no mandó datos.'}</p>;
  return (
    <div className="grid gap-4">
      {detail.disk_free_mb !== null && (
        <p className="flex items-center gap-2">
          <HardDriveIcon size={18} aria-hidden className="text-muted" />
          <span className="flex-1">Disco</span>
          <span className="tnum font-semibold">
            Libres {gigas(detail.disk_free_mb)}
            {detail.disk_busy_pct !== null && ` · ${percent(detail.disk_busy_pct)} en uso`}
          </span>
        </p>
      )}
      <table className="w-full text-left">
        <thead className="text-small text-muted">
          <tr>
            <th className="font-medium">Programa</th>
            <th className="text-right font-medium">Memoria</th>
            <th className="w-20 text-right font-medium">Procesador</th>
          </tr>
        </thead>
        {GROUPS.map(({ id, title }) => {
          const own = detail.tasks.filter((t) => t.group === id).sort((a, b) => b.ram_mb - a.ram_mb);
          if (!own.length) return null;
          return (
            <tbody key={id}>
              <tr>
                <th colSpan={3} scope="rowgroup" className="pt-3 pb-1 font-bold">
                  {title}
                </th>
              </tr>
              {own.map((t) => (
                <tr key={t.name} className="border-t border-hairline">
                  <td className="py-1.5 pr-2 wrap-anywhere">
                    {t.name}
                    {t.count > 1 && <span className="text-small text-muted"> × {t.count}</span>}
                  </td>
                  <td className="tnum py-1.5 text-right whitespace-nowrap">{memory(t.ram_mb)}</td>
                  <td className="tnum py-1.5 text-right whitespace-nowrap">{percent(t.cpu_pct)}</td>
                </tr>
              ))}
            </tbody>
          );
        })}
      </table>
    </div>
  );
}

function Limits({ host }: { host: Host }) {
  const [margin, setMargin] = useState<string | null>(null);
  const [temp, setTemp] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [tried, setTried] = useState(false);
  const read = (text: string): number => Number(text.trim().replace(',', '.') || NaN);
  const show = (mb: number): string => String(Math.round((mb / 1024) * 10) / 10).replace('.', ',');
  const gb = margin ?? show(host.margin_mb);
  const degrees = temp ?? String(host.max_temp);
  const mb = Math.round(read(gb) * 1024);
  const max = read(degrees);
  const badMargin = !(mb >= 0 && mb <= 1_048_576) ? 'Escriba un número, como 3 o 2,5.' : null;
  const badTemp = !(Number.isInteger(max) && max >= 25 && max <= 115) ? 'Escriba un número entero de 25 a 115.' : null;

  const save = async (): Promise<void> => {
    setTried(true);
    if (busy || badMargin || badTemp) return;
    setBusy(true);
    setError(null);
    // Sin tocar el campo se manda lo guardado: redondearlo lo cambiaría.
    const limits = { margin_mb: margin === null ? host.margin_mb : mb, max_temp: max };
    try {
      await api('PATCH', `/hosts/${host.id}`, limits);
      patchBoard((board) => ({ ...board, hosts: board.hosts.map((h) => (h.id === host.id ? { ...h, ...limits } : h)) }));
      setMargin(null);
      setTemp(null);
      setTried(false);
      toast(`Límites de ${host.name} guardados.`);
      void refreshBoard();
    } catch (cause) {
      setError(messageOf(cause));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form
      noValidate
      className="grid gap-4"
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <div className="grid gap-4 sm:grid-cols-2">
        <Field label="Memoria que queda libre (GB)" inputMode="decimal" value={gb} onChange={(event) => setMargin(event.target.value)} hint="Las pruebas nunca la usan." error={tried ? badMargin : null} />
        <Field label="Temperatura máxima (°C)" inputMode="numeric" value={degrees} onChange={(event) => setTemp(event.target.value)} hint="Al llegar, no entran pruebas nuevas." error={tried ? badTemp : null} />
      </div>
      {error && (
        <Notice tone="danger" icon={WarningIcon}>
          {error}
        </Notice>
      )}
      <Button type="submit" busy={busy} disabled={margin === null && temp === null} className="justify-self-start max-md:w-full">
        Guardar límites
      </Button>
    </form>
  );
}

function Tools({ host }: { host: Host }) {
  const [target, setTarget] = useState<Credential | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const revoke = async (credential: Credential): Promise<void> => {
    setBusy(true);
    setError(null);
    try {
      await api('DELETE', `/credentials/${credential.id}`);
      setTarget(null);
      toast(`${toolName(credential.tool)} quedó desconectado de ${host.name}.`);
      void refreshBoard();
    } catch (cause) {
      setError(messageOf(cause));
    } finally {
      setBusy(false);
    }
  };
  if (!host.credentials.length) return <p className="text-muted">Ninguna herramienta conectada.</p>;
  return (
    <>
      <ul>
        {host.credentials.map((credential) => (
          <li key={credential.id} className="flex items-center gap-3 border-t border-hairline py-1 first:border-t-0">
            <div className="min-w-0 flex-1">
              <p>{toolName(credential.tool)}</p>
              <p className="text-small text-muted">{credential.last_used_at ? `Se usó ${ago(credential.last_used_at)}` : 'Todavía no se usó'}</p>
            </div>
            <Button look="quiet" className="px-3" aria-label={`Desconectar ${toolName(credential.tool)}`} onClick={() => setTarget(credential)}>
              Desconectar
            </Button>
          </li>
        ))}
      </ul>
      {target && (
        <Confirm
          title={`¿Desconectar ${toolName(target.tool)}?`}
          text={
            target.tool === 'monitor'
              ? `${host.name} deja de mostrar sus programas. Para volver a conectarlo tendrá que aprobarlo otra vez.`
              : `Sus agentes en ${host.name} dejan de reportar y de recibir mensajes. Para volver a conectarla tendrá que aprobarla otra vez.`
          }
          action="Desconectar"
          busy={busy}
          error={error}
          onConfirm={() => void revoke(target)}
          onClose={() => {
            setTarget(null);
            setError(null);
          }}
        />
      )}
    </>
  );
}

const block = 'grid content-start gap-3 rounded-lg border border-hairline bg-surface p-4';

function PcDetail({ board, id }: { board: Board; id: Id }) {
  const scroller = useRef<HTMLDivElement>(null);
  useScrollMemory(scroller, 'pc');
  const host = board.hosts.find((h) => h.id === id);
  if (!host) {
    return <Empty title="Esa PC no existe" action={<Button onClick={() => go('/pcs', { replace: true })}>Ver las PCs</Button>} />;
  }
  const agents = board.stations.filter((s) => s.host_id === id);
  return (
    <section aria-label={host.name} className="flex h-full flex-col">
      <header className="safe-top shrink-0">
        <div className="safe-x flex min-h-16 items-center gap-1 max-md:pr-1 max-lg:pl-1">
          <IconButton icon={ArrowLeftIcon} label="Volver" onClick={() => goBack('/pcs')} className="lg:hidden" />
          <div className="min-w-0 flex-1">
            <h1 className="truncate text-title font-bold">{host.name}</h1>
            <p className="text-small text-muted">
              {systemName(host.os)}
              {host.cpu_threads ? ` · ${host.cpu_threads} hilos` : ''}
              {isOld(host) ? '' : ' · Conectada'}
            </p>
          </div>
          <Shortcuts />
        </div>
        <Offline />
      </header>
      <div ref={scroller} className="scroller min-h-0 flex-1">
        <div className="safe-x grid gap-4 pt-1 pb-8 xl:grid-cols-2">
          <div className="grid content-start gap-4">
            <section className={block}>
              <h2 className="text-title font-bold">Ahora</h2>
              <Readings host={host} />
            </section>
            <section className={block}>
              <h2 className="text-title font-bold">Pruebas</h2>
              <Tests board={board} host={id} />
            </section>
          </div>
          <div className="grid content-start gap-4">
            <section className={block}>
              <h2 className="text-title font-bold">Programas</h2>
              <Programs key={id} host={host} />
            </section>
            <section className={block}>
              <h2 className="text-title font-bold">Agentes</h2>
              {agents.length === 0 && <p className="text-muted">Ningún agente en esta PC.</p>}
              <ul>
                {agents.map((s) => (
                  <li key={s.id}>
                    <Link href={`/chats/${s.id}`} className="-mx-2 flex min-h-control flex-wrap items-center gap-x-2 rounded-md px-2 py-1 hover:bg-raised">
                      <span className="font-medium">{s.section}</span>
                      <span className="text-small text-muted">
                        {s.project} · {toolName(s.tool)}
                      </span>
                    </Link>
                  </li>
                ))}
              </ul>
            </section>
            <section className={block}>
              <h2 className="text-title font-bold">Límites</h2>
              <Limits key={id} host={host} />
            </section>
            <section className={block}>
              <h2 className="text-title font-bold">Conectadas a Coord</h2>
              <Tools host={host} />
            </section>
          </div>
        </div>
      </div>
    </section>
  );
}

export function Pcs({ board, open }: { board: Board; open: Id | null }) {
  const list = useRef<HTMLDivElement>(null);
  useScrollMemory(list, 'pcs', false);
  const running = board.leases.filter((l) => l.status === 'running').length;
  return (
    <div className="flex h-full">
      <section aria-label="Lista de PCs" className={cx('flex h-full w-full min-w-0 flex-col lg:w-[22.5rem] lg:shrink-0 lg:border-r lg:border-hairline', open !== null && 'max-lg:hidden')}>
        <Header title="PCs" aside={open !== null} />
        <div ref={list} className="scroller min-h-0 flex-1">
          <div className="safe-x grid gap-3 pt-1 pb-8 md:max-lg:grid-cols-2">
            {board.hosts.map((host) => (
              <HostRow key={host.id} board={board} host={host} current={host.id === open} />
            ))}
            {board.hosts.length === 0 ? (
              <Empty title="Todavía no hay PCs">
                <ConnectHelp />
              </Empty>
            ) : (
              <Disclosure label="Conectar otra PC" className="md:col-span-full">
                <div className="pt-1 text-muted">
                  <ConnectHelp />
                </div>
              </Disclosure>
            )}
          </div>
        </div>
      </section>
      <div className={cx('min-w-0 flex-1', open === null && 'max-lg:hidden')}>
        {open !== null ? (
          <PcDetail key={open} board={board} id={open} />
        ) : (
          <div className="grid h-full place-items-center">
            <Empty title="Elija una PC">
              <p>{running ? `Hay ${plural(running, 'prueba en marcha', 'pruebas en marcha')}.` : 'Ahora no corre ninguna prueba.'}</p>
            </Empty>
          </div>
        )}
      </div>
    </div>
  );
}
