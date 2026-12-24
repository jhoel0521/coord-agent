import { QueryClientProvider } from '@tanstack/react-query';
import { type ReactNode, useEffect, useState } from 'react';
import { Button } from '../components/Button';
import { EmptyState, ErrorNotice } from '../components/Notice';
import { Loading, Skeleton } from '../components/Skeleton';
import { Toaster } from '../components/Toast';
import { createQueryClient, useBoard, useSession } from '../lib/api';
import { formatTime } from '../lib/format';
import { type Board, type Filter, matchesFilter } from '../lib/types';
import { Activate } from './Activate';
import { Attention, isOpen } from './Attention';
import { isShown } from './Card';
import { Decisions } from './Decisions';
import { Header, type Tab } from './Header';
import { Hosts } from './Hosts';
import { Login } from './Login';
import { Project } from './Project';
import { Settings } from './Settings';

const client = createQueryClient();

/** Lo común de las dos páginas: datos, avisos y la puerta de entrada. */
function Shell({ children }: { children: ReactNode }) {
  return (
    <QueryClientProvider client={client}>
      <Gate>{children}</Gate>
      <Toaster />
    </QueryClientProvider>
  );
}

function Gate({ children }: { children: ReactNode }) {
  const session = useSession();
  if (session.data) return session.data.logged_in ? children : <Login />;
  return (
    <main className="mx-auto max-w-sm p-4">
      {session.isError
        ? <ErrorNotice centered error={session.error} onRetry={() => void session.refetch()} />
        : <BoardSkeleton centered />}
    </main>
  );
}

function readAddress(): { tab: Tab; filter: Filter } {
  const params = new URLSearchParams(location.search);
  const number = (key: string) => Number(params.get(key)) || undefined;
  return {
    tab: (['decisiones', 'ajustes'] as const).find((t) => t === params.get('tab')) ?? 'tablero',
    filter: { project: params.get('project') ?? undefined, station: number('agent'), host: number('pc') },
  };
}

/** Cambia solo lo suyo en la dirección y conserva lo demás. */
function address(tab: Tab, filter: Filter): URL {
  const url = new URL(location.href);
  const set = (key: string, value: string | number | undefined) =>
    value === undefined ? url.searchParams.delete(key) : url.searchParams.set(key, String(value));
  url.hash = '';
  set('tab', tab);
  set('project', filter.project);
  set('agent', filter.station);
  set('pc', filter.host);
  return url;
}

function Screens() {
  const board = useBoard();
  const [{ tab, filter }, setAddress] = useState(readAddress);

  useEffect(() => {
    const back = () => setAddress(readAddress());
    addEventListener('popstate', back);
    return () => removeEventListener('popstate', back);
  }, []);

  // La pestaña queda en el historial (el botón «atrás» del celular vuelve); el filtro, no.
  // Con `decision`, Decisions lleva a esa pregunta al montarse (#decision-<id>).
  const go = (next: Tab, decision?: number) => {
    if (next !== tab) {
      const url = address(next, filter);
      if (decision !== undefined) url.hash = `decision-${decision}`;
      history.pushState(null, '', url);
    }
    setAddress({ tab: next, filter });
    scrollTo(0, 0);
  };
  const setFilter = (next: Filter) => {
    history.replaceState(null, '', address(tab, next));
    setAddress({ tab, filter: next });
  };

  const data = board.data;
  const view = data && select(data, filter);

  return (
    <>
      <Header
        board={data}
        tab={tab}
        filter={filter}
        counts={view?.counts ?? { doing: 0, todo: 0, done: 0, pending: 0 }}
        onTab={go}
        onFilter={setFilter}
      />
      <main className="mx-auto flex max-w-7xl flex-col gap-6 p-4 pb-12 md:p-6 md:pb-12">
        {board.isError && (
          <ErrorNotice
            error={data
              ? `${board.error.message} Se muestra lo que había a las ${formatTime(new Date(board.dataUpdatedAt).toISOString(), data.tz)}.`
              : board.error}
            onRetry={() => void board.refetch()}
          />
        )}
        {!data && !board.isError && <BoardSkeleton />}
        {data && view && (
          <>
            {tab === 'ajustes' ? (
              <Settings board={data} />
            ) : tab === 'decisiones' ? (
              <Decisions board={data} filter={filter} />
            ) : data.stations.length === 0 ? (
              <>
                <FirstDay centered={data.hosts.length === 0} />
                {data.hosts.length > 0 && <Hosts board={data} hosts={data.hosts} />}
              </>
            ) : (
              <>
                <Attention
                  stations={view.stations}
                  decisions={data.decisions}
                  cards={view.cards}
                  now={data.now}
                  unread={view.unread}
                  onOpen={(id) => go('decisiones', id)}
                />
                {view.projects.length === 0 && (
                  <EmptyState action={<Button onClick={() => setFilter({})}>Quitar filtros</Button>}>
                    Ningún agente coincide con el filtro.
                  </EmptyState>
                )}
                {view.projects.map((p) => <Project key={p.name} board={data} {...p} />)}
                {view.hosts.length > 0 && <Hosts board={data} hosts={view.hosts} />}
              </>
            )}
          </>
        )}
      </main>
    </>
  );
}

/** Lo que el filtro deja ver, ya separado por proyecto. */
function select(board: Board, filter: Filter) {
  const stations = new Map(board.stations.filter((s) => matchesFilter(s, filter)).map((s) => [s.id, s]));
  const cards = board.cards.filter((c) => stations.has(c.station_id) && isShown(c));
  const open = board.decisions.filter((d) => stations.has(d.station_id) && isOpen(d));
  const projects = [...new Set([...stations.values()].map((s) => s.project))]
    .sort((a, b) => a.localeCompare(b, 'es'))
    .map((name) => {
      const own = [...stations.values()].filter((s) => s.project === name);
      const ids = new Set(own.map((s) => s.id));
      return {
        name,
        stations: own,
        cards: cards.filter((c) => ids.has(c.station_id)),
        pending: open.filter((d) => ids.has(d.station_id)).length,
      };
    });
  const filtered = filter.project !== undefined || filter.station !== undefined;
  const hosts = board.hosts.filter((h) =>
    filter.host !== undefined ? h.id === filter.host : !filtered || [...stations.values()].some((s) => s.host_id === h.id));
  const count = (col: 'doing' | 'todo' | 'done') => cards.filter((c) => c.col === col).length;

  return {
    stations,
    cards,
    projects,
    hosts,
    unread: cards.filter((c) => c.read_at === null).map((c) => c.id),
    counts: { doing: count('doing'), todo: count('todo'), done: count('done'), pending: open.length },
  };
}

/** Silueta del tablero mientras llegan los datos. */
function BoardSkeleton({ centered }: { centered?: boolean }) {
  return (
    <Loading className="gap-6">
      <Skeleton className="h-24 w-full" />
      <Skeleton className={centered ? 'h-8 w-full' : 'h-8 w-48'} />
      <Skeleton className="h-48 w-full" />
    </Loading>
  );
}

function FirstDay({ centered }: { centered: boolean }) {
  const command = 'mt-1 block rounded-sm bg-raised px-2 py-1 font-mono text-data break-words';
  const whole = 'whitespace-nowrap'; // que no se corte en los guiones
  return (
    <section className={`flex w-full max-w-xl flex-col gap-3 py-12 ${centered ? 'mx-auto text-center' : ''}`}>
      <h2 className="text-xl font-semibold">Todavía no hay agentes</h2>
      <p>Primero, pídale a un agente que corra esto y apruebe el código: <code className={command}>coord login {location.origin}</code></p>
      <p>Después, que tome su puesto: <code className={command}>coord start <span className={whole}>--section backend</span> <span className={whole}>--goal "Llegar al MVP"</span></code></p>
    </section>
  );
}

export default function App() {
  return (
    <Shell>
      <Screens />
    </Shell>
  );
}

export function ActivatePage() {
  const code = new URLSearchParams(location.search).get('codigo') ?? '';
  return (
    <Shell>
      <Activate code={code} />
    </Shell>
  );
}
