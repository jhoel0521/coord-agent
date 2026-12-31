import { useEffect, useRef } from 'react';
import { startBoard, stopBoard, useBoardState } from '../lib/board';
import { pruneDrafts } from '../lib/drafts';
import { startOutbox } from '../lib/outbox';
import { pendingOf } from '../lib/pending';
import type { Route } from '../lib/router';
import { go, parse, safePath, useEntry } from '../lib/router';
import { trackViewport } from '../lib/viewport';
import { Button } from '../ui/Button';
import { Empty, Skeleton } from '../ui/parts';
import { Toasts } from '../ui/Toasts';
import { Activate } from './Activate';
import { AgentChat } from './AgentChat';
import { Chats } from './Chats';
import { ForYou } from './ForYou';
import { Login } from './Login';
import { Pcs } from './Pcs';
import { Search } from './Search';
import { Settings } from './Settings';
import { Menu, Screen } from './Shell';
import { TaskBoard } from './TaskBoard';

const TITLES: Record<Route['name'], string> = {
  home: 'Para usted',
  chats: 'Chats',
  chat: 'Chat',
  board: 'Tablero',
  pcs: 'PCs',
  pc: 'PC',
  search: 'Buscar',
  settings: 'Ajustes',
  login: 'Entrar',
  activate: 'Aprobar una PC',
  unknown: 'No existe',
};

function Place({ route }: { route: Route }) {
  const { board, offline, error } = useBoardState();
  if (!board) {
    return (
      <Screen title={TITLES[route.name]}>
        {offline || error ? (
          <Empty title="No se pudo cargar">
            <p>{error ?? 'No hay conexión con Coord. Se vuelve a intentar solo.'}</p>
          </Empty>
        ) : (
          <Skeleton />
        )}
      </Screen>
    );
  }
  switch (route.name) {
    case 'home':
      return <ForYou board={board} />;
    case 'chats':
    case 'chat':
      return (
        <Chats board={board} archived={route.name === 'chats' && route.archived} open={route.name === 'chat' ? route.id : null}>
          {route.name === 'chat' && <AgentChat key={route.id} board={board} id={route.id} at={route.at} />}
        </Chats>
      );
    case 'board':
      return <TaskBoard board={board} project={route.project} />;
    case 'pcs':
    case 'pc':
      return <Pcs board={board} open={route.name === 'pc' ? route.id : null} />;
    case 'search':
      return <Search q={route.q} />;
    case 'settings':
      return <Settings board={board} />;
    default:
      return (
        <Screen title="No existe">
          <Empty title="Esta dirección no existe" action={<Button onClick={() => go('/', { replace: true })}>Ir a «Para usted»</Button>} />
        </Screen>
      );
  }
}

export function App() {
  const { href } = useEntry();
  const route = parse(href);
  const { board, signedOut } = useBoardState();
  const app = useRef<HTMLDivElement>(null);
  const main = useRef<HTMLElement>(null);
  const alone = route.name === 'login' || route.name === 'activate';
  const pending = board ? pendingOf(board).length : 0;

  useEffect(() => {
    pruneDrafts();
    return startOutbox();
  }, []);
  useEffect(() => (app.current ? trackViewport(app.current) : undefined), []);
  useEffect(() => {
    // Los avisos anteriores abren `/?tab=…`: ahora todo eso está en «Para usted».
    if (route.name === 'home' && href !== '/') go('/', { replace: true });
  }, [href, route.name]);
  useEffect(() => {
    if (alone) return;
    startBoard();
    return stopBoard;
  }, [alone]);
  useEffect(() => {
    if (signedOut && !alone) go(`/entrar?volver=${encodeURIComponent(safePath(href))}`, { replace: true });
  }, [signedOut, alone, href]);
  useEffect(() => {
    document.title = `${pending && !alone ? `(${pending}) ` : ''}${TITLES[route.name]} · Coord`;
  }, [pending, route.name, alone]);

  const place = href.split('?')[0];
  const first = useRef(true);
  useEffect(() => {
    // Quien usa lector de pantalla o teclado empieza en el lugar nuevo, no en el menú.
    if (first.current) first.current = false;
    else if (!main.current?.contains(document.activeElement)) main.current?.focus({ preventScroll: true });
  }, [place]);

  return (
    <div ref={app} className="app flex flex-col bg-bg md:flex-row">
      {!alone && <Menu route={route} pending={pending} />}
      <main ref={main} tabIndex={-1} className="relative order-first min-h-0 min-w-0 flex-1 md:order-none">
        {route.name === 'login' ? (
          <Login next={safePath(route.next)} />
        ) : route.name === 'activate' ? (
          <Activate code={route.code} />
        ) : (
          <Place route={route} />
        )}
        {route.name !== 'chat' && <Toasts />}
      </main>
    </div>
  );
}
