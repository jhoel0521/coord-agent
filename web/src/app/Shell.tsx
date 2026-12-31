import type { ReactNode } from 'react';
import { useRef } from 'react';
import { useBoardState } from '../lib/board';
import { timeOf } from '../lib/format';
import type { Route } from '../lib/router';
import { Link, goBack, useScrollMemory } from '../lib/router';
import { CoordSymbol } from '../ui/Arrow';
import { IconButton } from '../ui/Button';
import { cx } from '../ui/cx';
import type { Icon } from '../ui/icons';
import { ArrowLeftIcon, ChatsCircleIcon, DesktopTowerIcon, GearSixIcon, KanbanIcon, MagnifyingGlassIcon, TrayIcon, WifiSlashIcon } from '../ui/icons';

interface Item {
  href: string;
  label: string;
  icon: Icon;
  names: Route['name'][];
}

const PLACES: Item[] = [
  { href: '/', label: 'Para usted', icon: TrayIcon, names: ['home'] },
  { href: '/chats', label: 'Chats', icon: ChatsCircleIcon, names: ['chats', 'chat'] },
  { href: '/tablero', label: 'Tablero', icon: KanbanIcon, names: ['board'] },
  { href: '/pcs', label: 'PCs', icon: DesktopTowerIcon, names: ['pcs', 'pc'] },
];
const TOOLS: Item[] = [
  { href: '/buscar', label: 'Buscar', icon: MagnifyingGlassIcon, names: ['search'] },
  { href: '/ajustes', label: 'Ajustes', icon: GearSixIcon, names: ['settings'] },
];

function MenuItem({ item, active, badge }: { item: Item; active: boolean; badge?: { n: number; label: string; strong: boolean } }) {
  const Glyph = item.icon;
  return (
    <Link
      href={item.href}
      aria-current={active ? 'page' : undefined}
      className={cx(
        'group flex h-menu min-w-0 flex-1 flex-col items-center justify-center gap-0.5 rounded-md text-small font-medium',
        'focus-visible:-outline-offset-2 focus-visible:outline-shell-text md:w-full md:flex-none',
        active ? 'text-shell-text' : 'text-shell-muted hover:text-shell-text',
      )}
    >
      <span
        className={cx(
          'relative grid h-8 w-14 place-items-center rounded-full transition-colors duration-(--quick)',
          active ? 'bg-shell-raised' : 'group-hover:bg-shell-raised',
        )}
      >
        <Glyph size={24} weight={active ? 'fill' : 'regular'} aria-hidden />
        {badge && badge.n > 0 && (
          <span
            className={cx(
              'tnum absolute -top-1 left-8 grid h-5 min-w-5 place-items-center rounded-full px-1 text-small leading-none font-bold ring-2 ring-shell',
              badge.strong ? 'bg-shell-action text-shell-on-action' : 'bg-shell-text text-shell',
            )}
          >
            <span aria-hidden>{badge.n > 99 ? '99+' : badge.n}</span>
          </span>
        )}
      </span>
      <span className="leading-tight whitespace-nowrap">{item.label}</span>
      {badge && badge.n > 0 && <span className="sr-only">{badge.label}</span>}
    </Link>
  );
}

/** Abajo en el celular y a la izquierda desde 768 px. En un chat del celular lo reemplaza la caja de escribir. */
export function Menu({ route, pending }: { route: Route; pending: number }) {
  const { board } = useBoardState();
  const unread = board?.stations.filter((s) => s.unread > 0).length ?? 0;
  const badges: Record<string, { n: number; label: string; strong: boolean }> = {
    '/': { n: pending, label: `${pending} por atender`, strong: true },
    '/chats': { n: unread, label: `${unread} con algo sin leer`, strong: false },
  };
  const draw = (item: Item): ReactNode => (
    <MenuItem key={item.href} item={item} active={item.names.includes(route.name)} badge={badges[item.href]} />
  );
  return (
    <nav
      aria-label="Lugares"
      className={cx(
        'bottom-menu safe-bottom shrink-0 border-t border-transparent bg-shell text-shell-text dark:border-hairline',
        'md:flex md:w-rail md:flex-col md:overflow-y-auto md:border-t-0 md:border-r md:px-1.5 md:py-3',
        route.name === 'chat' && 'max-md:hidden',
      )}
    >
      <CoordSymbol onShell className="mx-auto mb-4 hidden size-10 shrink-0 md:block" />
      <div className="flex px-[max(0.25rem,env(safe-area-inset-left))] md:flex-col md:gap-1 md:px-0">{PLACES.map(draw)}</div>
      <div className="mt-auto hidden md:block md:pt-4">{TOOLS.map(draw)}</div>
    </nav>
  );
}

/** Desde cuándo no llega nada. Lo último sigue a la vista. */
export function Offline() {
  const { offline, since, board } = useBoardState();
  if (!offline || !board) return null;
  return (
    <p role="status" className="safe-x flex items-center gap-2 border-y border-hairline bg-raised py-2 text-small font-medium text-warning">
      <WifiSlashIcon size={18} weight="bold" aria-hidden className="shrink-0" />
      <span>Sin conexión{since ? ` desde las ${timeOf(since)}` : ''}. Esto es lo último que llegó.</span>
    </p>
  );
}

/** Búsqueda y ajustes, siempre a un toque. Desde 768 px están en el menú. */
export function Shortcuts() {
  return (
    <div className="flex md:hidden">
      {TOOLS.map(({ href, label, icon: Glyph }) => (
        <Link key={href} href={href} aria-label={label} className="grid size-12 place-items-center rounded-md hover:bg-raised">
          <Glyph size={24} aria-hidden />
        </Link>
      ))}
    </div>
  );
}

interface HeaderProps {
  title: string;
  /** Hay otra cosa abierta al lado, y ella lleva el título de la página. */
  aside?: boolean;
  back?: string;
  shortcuts?: boolean;
  children?: ReactNode;
}

export function Header({ title, aside = false, back, shortcuts = true, children }: HeaderProps) {
  const Title = aside ? 'h2' : 'h1';
  return (
    <header className="safe-top shrink-0">
      <div className="safe-x flex min-h-16 flex-wrap items-center gap-x-1 gap-y-2 py-2 max-md:pr-1">
        {back && <IconButton icon={ArrowLeftIcon} label="Volver" onClick={() => goBack(back)} className="-ml-3" />}
        <Title className="min-w-0 flex-1 text-display font-bold">{title}</Title>
        {children}
        {shortcuts && <Shortcuts />}
      </div>
      <Offline />
    </header>
  );
}

/** Un lugar con su título y su contenido, que se desplaza solo. */
export function Screen({ children, wide = false, ...header }: HeaderProps & { wide?: boolean; children: ReactNode; actions?: ReactNode }) {
  const { actions, ...rest } = header;
  const scroller = useRef<HTMLDivElement>(null);
  useScrollMemory(scroller, header.title);
  return (
    <section className="flex h-full flex-col">
      <Header {...rest}>{actions}</Header>
      <div ref={scroller} className="scroller min-h-0 flex-1">
        <div className={cx('safe-x pt-1 pb-8', !wide && 'max-w-3xl')}>{children}</div>
      </div>
    </section>
  );
}
