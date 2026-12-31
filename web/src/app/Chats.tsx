import type { ReactNode } from 'react';
import { useEffect, useRef, useState } from 'react';
import { api, messageOf } from '../lib/api';
import { hostName } from '../lib/board';
import { howMany, lastLine, plural, shortWhen, toolName } from '../lib/format';
import { projectsOf } from '../lib/pending';
import { Link, useScrollMemory } from '../lib/router';
import { saved } from '../lib/store';
import type { ArchivedChat, Board, Id, LastEvent, Station } from '../lib/types';
import { AgentMark, Formation } from '../ui/Arrow';
import { Button } from '../ui/Button';
import { cx } from '../ui/cx';
import { ArchiveIcon, CaretDownIcon, CaretRightIcon, EarIcon } from '../ui/icons';
import { Count, Empty, Skeleton } from '../ui/parts';
import { Header } from './Shell';

interface RowProps {
  id: Id;
  section: string;
  place: string;
  last: LastEvent | null;
  unread?: number;
  listening?: boolean;
  current?: boolean;
}

function ChatRow({ id, section, place, last, unread = 0, listening, current }: RowProps) {
  return (
    <Link
      href={`/chats/${id}`}
      aria-current={current ? 'page' : undefined}
      className={cx(
        'flex items-start gap-3 rounded-md px-3 py-2.5 focus-visible:-outline-offset-2',
        current ? 'bg-raised ring-1 ring-border ring-inset' : 'hover:bg-raised',
      )}
    >
      <AgentMark lit={unread > 0} className={current && unread === 0 ? 'bg-surface' : undefined} />
      <span className="min-w-0 flex-1">
        <span className="flex items-baseline gap-2">
          <span className="min-w-0 flex-1 truncate font-semibold">{section}</span>
          {last && (
            <time dateTime={last.at} className="tnum shrink-0 text-small text-muted">
              {shortWhen(last.at)}
            </time>
          )}
        </span>
        <span className="flex flex-wrap items-center gap-x-2 text-small text-muted">
          {place}
          {listening && (
            <span className="inline-flex items-center gap-1 text-success">
              <EarIcon size={14} weight="bold" aria-hidden />
              Escuchando
            </span>
          )}
        </span>
        <span className="mt-0.5 flex items-center gap-2">
          <span className={cx('min-w-0 flex-1 truncate', unread > 0 ? 'font-medium' : 'text-muted')}>{last ? lastLine(last) : 'Todavía no pasó nada'}</span>
          {unread > 0 && <Count n={unread} strong label={`${howMany(unread)} sin leer`} />}
        </span>
      </span>
    </Link>
  );
}

const CLOSED = 'coord:proyectos-plegados';

function ProjectGroup({ board, project, open }: { board: Board; project: string; open: Id | null }) {
  const [closed, setClosed] = useState(() => saved.read<string[]>(CLOSED, []).includes(project));
  const recent = (s: Station): string => s.last_event?.at ?? '';
  const stations = board.stations.filter((s) => s.project === project).sort((a, b) => recent(b).localeCompare(recent(a)) || a.id - b.id);
  const lit = stations.filter((s) => s.unread > 0).length;
  const toggle = (): void => {
    setClosed(!closed);
    const others = saved.read<string[]>(CLOSED, []).filter((p) => p !== project);
    saved.write(CLOSED, closed ? others : [...others, project]);
  };
  return (
    <section>
      <h2>
        <button type="button" aria-expanded={!closed} onClick={toggle} className="flex min-h-12 w-full items-center gap-3 rounded-md px-3 text-left hover:bg-raised">
          <Formation total={stations.length} lit={lit} />
          <span className="min-w-0 flex-1 text-title font-bold wrap-anywhere">{project}</span>
          <span className="text-small text-muted">{closed && lit > 0 ? `${lit} con algo sin leer` : plural(stations.length, 'agente', 'agentes')}</span>
          <CaretDownIcon size={16} weight="bold" aria-hidden className={cx('shrink-0 text-muted transition-transform duration-(--quick)', closed && '-rotate-90')} />
        </button>
      </h2>
      {!closed && (
        <ul className="grid gap-0.5">
          {stations.map((s) => (
            <li key={s.id}>
              <ChatRow
                id={s.id}
                section={s.section}
                place={`${toolName(s.tool)} · ${hostName(board, s.host_id)}`}
                last={s.last_event}
                unread={s.unread}
                listening={s.listening}
                current={s.id === open}
              />
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function Archived() {
  const [chats, setChats] = useState<ArchivedChat[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [turn, setTurn] = useState(0);
  useEffect(() => {
    let alive = true;
    setError(null);
    api<{ chats: ArchivedChat[] }>('GET', '/chats/archived').then(
      (r) => alive && setChats(r.chats),
      (cause: unknown) => alive && setError(messageOf(cause)),
    );
    return () => {
      alive = false;
    };
  }, [turn]);
  if (error) {
    return (
      <Empty title="No se pudo cargar" action={<Button onClick={() => setTurn(turn + 1)}>Intentar de nuevo</Button>}>
        <p>{error}</p>
      </Empty>
    );
  }
  if (!chats) return <Skeleton />;
  if (!chats.length) return <Empty title="No hay chats archivados">Cuando quite un agente, su chat queda aquí.</Empty>;
  const sorted = [...chats].sort((a, b) => b.archived_at.localeCompare(a.archived_at));
  return (
    <ul className="grid gap-0.5">
      {sorted.map((chat) => (
        <li key={chat.id}>
          <ChatRow id={chat.id} section={chat.section} place={`${chat.project} · ${toolName(chat.tool)} · ${chat.host}`} last={chat.last_event} />
        </li>
      ))}
    </ul>
  );
}

export function ConnectHelp() {
  const origin = typeof location === 'undefined' ? '' : location.origin;
  return (
    <div className="grid gap-3 text-left">
      <p>En la PC donde trabaja su agente, abra la terminal y pegue el renglón de su sistema:</p>
      <p className="font-semibold text-text">Linux</p>
      <code className="block rounded-md bg-raised p-3 font-sans text-text wrap-anywhere select-all">curl -fsSL {origin}/install.sh | sh</code>
      <p className="font-semibold text-text">Windows</p>
      <code className="block rounded-md bg-raised p-3 font-sans text-text wrap-anywhere select-all">irm {origin}/install.ps1 | iex</code>
      <p>Después pídale a su agente que se conecte a Coord. Le va a dar un enlace para aprobar la PC.</p>
    </div>
  );
}

interface ChatsProps {
  board: Board;
  archived: boolean;
  open: Id | null;
  children?: ReactNode;
}

/** La lista y, al lado o encima, el chat. En pantallas chicas se ve una parte por vez. */
export function Chats({ board, archived, open, children }: ChatsProps) {
  const list = useRef<HTMLDivElement>(null);
  // Al lado de un chat, la lista no se mueve aunque se pase de uno a otro.
  useScrollMemory(list, archived ? 'archivados' : 'chats', false);
  const inChat = open !== null;
  return (
    <div className="flex h-full">
      <section aria-label="Lista de chats" className={cx('flex h-full w-full min-w-0 flex-col lg:w-[22.5rem] lg:shrink-0 lg:border-r lg:border-hairline', inChat && 'max-lg:hidden')}>
        <Header title={archived ? 'Archivados' : 'Chats'} aside={inChat} back={archived ? '/chats' : undefined} />
        <div ref={list} className="scroller min-h-0 flex-1">
          <nav aria-label="Chats" className="grid gap-4 px-1 pb-8 md:px-2">
            {archived ? (
              <Archived />
            ) : (
              <>
                {board.stations.length === 0 && (
                  <Empty title="Todavía no hay agentes">
                    <ConnectHelp />
                  </Empty>
                )}
                {projectsOf(board).map((project) => (
                  <ProjectGroup key={project} board={board} project={project} open={open} />
                ))}
                <Link href="/chats?ver=archivados" className="flex min-h-12 items-center gap-3 rounded-md px-3 font-medium hover:bg-raised">
                  <ArchiveIcon size={24} aria-hidden className="text-muted" />
                  <span className="flex-1">Archivados</span>
                  <CaretRightIcon size={16} weight="bold" aria-hidden className="text-muted" />
                </Link>
              </>
            )}
          </nav>
        </div>
      </section>
      <div className={cx('min-w-0 flex-1', !inChat && 'max-lg:hidden')}>
        {inChat ? (
          children
        ) : (
          <div className="grid h-full place-items-center">
            <Empty title="Elija un chat">
              <p>Cada agente tiene el suyo, con todo lo que pasó.</p>
            </Empty>
          </div>
        )}
      </div>
    </div>
  );
}
