import { QueryClientProvider } from '@tanstack/react-query';
import { type ReactNode, useState } from 'react';
import { Toaster, toast } from 'sonner';
import { Button } from '../components/Button';
import { ErrorNotice } from '../components/Notice';
import { createQueryClient, useBoard, useLogout, useSession } from '../lib/api';
import type { Filter } from '../lib/types';
import { Activate } from './Activate';
import { Decisions } from './Decisions';
import { Login } from './Login';
import { Settings } from './Settings';

type Tab = 'tablero' | 'decisiones';

const client = createQueryClient();

/** Lo común de las dos páginas: datos, avisos y la puerta de entrada. */
function Shell({ children }: { children: ReactNode }) {
  return (
    <QueryClientProvider client={client}>
      <Gate>{children}</Gate>
      <Toaster theme="system" position="top-center" />
    </QueryClientProvider>
  );
}

function Gate({ children }: { children: ReactNode }) {
  const session = useSession();
  if (session.data) return session.data.logged_in ? children : <Login />;
  return (
    <main className="mx-auto max-w-sm p-4">
      {session.isError
        ? <ErrorNotice error={session.error} onRetry={() => void session.refetch()} />
        : <p className="text-muted">Cargando…</p>}
    </main>
  );
}

function readAddress(): { tab: Tab; filter: Filter } {
  const params = new URLSearchParams(location.search);
  const number = (key: string) => Number(params.get(key)) || undefined;
  return {
    tab: params.get('tab') === 'decisiones' ? 'decisiones' : 'tablero',
    filter: { project: params.get('project') ?? undefined, station: number('agent'), host: number('pc') },
  };
}

function Screens() {
  const board = useBoard();
  const logout = useLogout();
  const [{ tab, filter }, setAddress] = useState(readAddress);
  const [settingsOpen, setSettingsOpen] = useState(false);

  const go = (next: Tab) => {
    const url = new URL(location.href);
    url.searchParams.set('tab', next);
    history.replaceState(null, '', url);
    setAddress(readAddress());
  };

  return (
    <main className="mx-auto flex max-w-7xl flex-col gap-6 p-4 md:p-6">
      <header className="flex flex-wrap items-center gap-2">
        <h1 className="mr-auto text-xl font-semibold">Coord</h1>
        <nav className="flex gap-1">
          <Button variant={tab === 'tablero' ? 'secondary' : 'ghost'} aria-current={tab === 'tablero' || undefined} onClick={() => go('tablero')}>Tablero</Button>
          <Button variant={tab === 'decisiones' ? 'secondary' : 'ghost'} aria-current={tab === 'decisiones' || undefined} onClick={() => go('decisiones')}>Decisiones</Button>
        </nav>
        <Button variant="ghost" onClick={() => setSettingsOpen(true)}>Ajustes</Button>
        <Button variant="ghost" busy={logout.isPending} onClick={() => logout.mutate(undefined, { onError: (e) => toast.error(e.message) })}>Salir</Button>
      </header>

      {board.isError && <ErrorNotice error={board.error} onRetry={() => void board.refetch()} />}
      {!board.data && !board.isError && <p className="text-muted">Cargando…</p>}
      {board.data && (
        <>
          {tab === 'decisiones'
            ? <Decisions board={board.data} filter={filter} />
            : <p className="text-muted">El tablero todavía no está armado.</p>}
          <Settings board={board.data} open={settingsOpen} onClose={() => setSettingsOpen(false)} />
        </>
      )}
    </main>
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
