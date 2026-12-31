import { useEffect, useState } from 'react';
import { chatPath, readCards } from '../lib/actions';
import { ago, plural, safeUrl } from '../lib/format';
import { projectsOf } from '../lib/pending';
import { Link, go } from '../lib/router';
import { saved } from '../lib/store';
import type { Board, Card, Column, Station } from '../lib/types';
import { AgentMark, Formation } from '../ui/Arrow';
import { Button, buttonClass } from '../ui/Button';
import { cx } from '../ui/cx';
import { ArrowSquareOutIcon, CaretDownIcon, CheckCircleIcon, CheckIcon, ClockIcon, HourglassIcon, PlayCircleIcon, WarningIcon } from '../ui/icons';
import type { Icon } from '../ui/icons';
import { Empty, LongText, Segments, Tag } from '../ui/parts';
import { StatusTag } from './AgentPanel';
import { ReadAll } from './ForYou';
import { Progress } from './Progress';
import { Screen } from './Shell';
import { placeOf } from './Who';

type Part = 'progress' | Column;

const COLUMNS: { id: Column; title: string; icon: Icon; empty: string }[] = [
  { id: 'doing', title: 'En marcha', icon: PlayCircleIcon, empty: 'Nadie está con una tarea.' },
  { id: 'todo', title: 'Por hacer', icon: HourglassIcon, empty: 'No queda nada por hacer.' },
  { id: 'done', title: 'Terminado', icon: CheckCircleIcon, empty: 'Lo terminado y ya leído está en cada chat.' },
];

function Task({ card, station, showProject }: { card: Card; station: Station; showProject: boolean }) {
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const link = safeUrl(card.ref);
  const unread = !card.read_at && (card.important || card.col === 'done');
  return (
    <li className="rounded-lg border border-hairline bg-surface">
      <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="flex w-full items-start gap-3 rounded-lg p-3 text-left hover:bg-raised">
        <span className="min-w-0 flex-1">
          <span className={cx('block wrap-anywhere', unread ? 'font-bold' : 'font-medium')}>{card.title}</span>
          <span className="block text-small text-muted">
            {station.section}
            {showProject && ` · ${station.project}`}
          </span>
          <span className="flex flex-wrap gap-x-3">
            {card.assigned && (
              <Tag icon={ClockIcon} tone="warning">
                Sin tomar
              </Tag>
            )}
            {card.important && (
              <Tag icon={WarningIcon} tone="warning">
                Importante
              </Tag>
            )}
            {unread && <Tag>Sin leer</Tag>}
            {card.eta && card.col !== 'done' && <Tag icon={HourglassIcon}>{card.eta}</Tag>}
          </span>
        </span>
        <CaretDownIcon size={16} weight="bold" aria-hidden className={cx('mt-1 shrink-0 text-muted transition-transform duration-(--quick)', open && 'rotate-180')} />
      </button>
      {open && (
        <div className="grid gap-3 px-3 pb-3">
          {card.summary ? <LongText text={card.summary} /> : <p className="text-muted">Sin más detalle.</p>}
          {card.assigned && <p>Usted dio esta tarea. El agente todavía no la tomó.</p>}
          <p className="text-small text-muted">
            {card.section && `${card.section} · `}
            {card.updated_at && `Cambió ${ago(card.updated_at)}`}
          </p>
          {link && (
            <a href={link} target="_blank" rel="noreferrer" className="inline-flex min-h-control w-fit items-center gap-1.5 underline underline-offset-4">
              Abrir el enlace <ArrowSquareOutIcon size={18} aria-label="(se abre aparte)" />
            </a>
          )}
          <div className="flex flex-wrap gap-2">
            <Link href={chatPath(station.id, card.event_id)} className={buttonClass('plain', 'flex-auto whitespace-nowrap')}>
              Abrir en el chat
            </Link>
            {unread && (
              <Button
                icon={CheckIcon}
                busy={busy}
                className="flex-auto whitespace-nowrap"
                onClick={() => {
                  setBusy(true);
                  void readCards([card]).finally(() => setBusy(false));
                }}
              >
                Marcar como leído
              </Button>
            )}
          </div>
        </div>
      )}
    </li>
  );
}

function AgentProgress({ board, station }: { board: Board; station: Station }) {
  return (
    <li>
      <Link href={`/chats/${station.id}`} className="-mx-2 grid gap-2 rounded-md p-2 hover:bg-raised">
        <span className="flex items-start gap-3">
          <AgentMark lit={station.unread > 0} className="size-8" />
          <span className="min-w-0 flex-1">
            <span className="block leading-tight font-semibold wrap-anywhere">{station.section}</span>
            <span className="block text-small text-muted">{placeOf(board, station)}</span>
          </span>
        </span>
        {station.goal && <span>{station.goal}</span>}
        <Progress station={station} />
        <StatusTag station={station} />
      </Link>
    </li>
  );
}

const PART = 'coord:parte-del-tablero';

export function TaskBoard({ board, project }: { board: Board; project: string | null }) {
  const [part, setPart] = useState<Part>(() => saved.read<Part>(PART, 'doing'));
  useEffect(() => saved.write(PART, part), [part]);
  const projects = projectsOf(board);
  const active = project !== null && projects.includes(project) ? project : null;
  const shown = active === null ? projects : [active];
  const stations = new Map(board.stations.filter((s) => shown.includes(s.project)).map((s) => [s.id, s]));
  const cards = board.cards.filter((c) => stations.has(c.station_id));
  const inColumn = (col: Column): Card[] => {
    const own = cards.filter((c) => c.col === col);
    // Lo importante primero; lo terminado, de lo último a lo más viejo.
    return own.sort((a, b) => Number(b.important && !b.read_at) - Number(a.important && !a.read_at) || (col === 'done' ? (b.updated_at ?? '').localeCompare(a.updated_at ?? '') : 0));
  };
  const visible = (id: Part): string => cx('min-w-0 content-start gap-3 md:grid', part === id ? 'grid' : 'hidden');

  return (
    <Screen
      title="Tablero"
      wide
      actions={
        projects.length > 1 && (
          <label className="max-md:order-last max-md:w-full max-md:pr-3">
            <span className="sr-only">Proyecto</span>
            <select
              value={active ?? ''}
              onChange={(event) => go(event.target.value ? `/tablero?proyecto=${encodeURIComponent(event.target.value)}` : '/tablero', { replace: true })}
              className="min-h-control w-full rounded-md border border-border bg-surface px-3 font-medium hover:border-text"
            >
              <option value="">Todos los proyectos</option>
              {projects.map((p) => (
                <option key={p}>{p}</option>
              ))}
            </select>
          </label>
        )
      }
    >
      {board.stations.length === 0 ? (
        <Empty title="Todavía no hay tareas">
          <p>Aparecen cuando un agente reporta o cuando usted le da una desde su chat.</p>
        </Empty>
      ) : (
        <>
          <Segments<Part>
            name="parte"
            label="Qué parte ver"
            className="sticky top-0 z-10 mb-4 md:hidden [&_label]:flex-col [&_label]:gap-0 [&_label]:py-1 [&_label]:text-center [&_label]:leading-tight"
            value={part}
            onChange={setPart}
            options={[...COLUMNS.map(({ id, title }) => ({ value: id, label: title, count: inColumn(id).length })), { value: 'progress' as const, label: 'Avance', count: stations.size }]}
          />
          <div className="grid gap-x-6 gap-y-8 md:grid-cols-3 xl:grid-cols-[repeat(3,minmax(0,1fr))_20rem]">
            {COLUMNS.map(({ id, title, icon: Glyph, empty }) => {
              const own = inColumn(id);
              const unread = own.filter((c) => !c.read_at);
              return (
                <section key={id} aria-label={title} className={visible(id)}>
                  <div className="flex min-h-control items-center gap-2 max-md:hidden">
                    <h2 className="flex items-center gap-2 text-title font-bold">
                      <Glyph size={20} weight="bold" aria-hidden className="text-muted" />
                      {title}
                      <span className="tnum font-normal text-muted">{own.length}</span>
                    </h2>
                  </div>
                  {id === 'done' && unread.length > 0 && <ReadAll cards={unread} className="-my-2 -ml-3 justify-self-start" />}
                  {own.length === 0 && <p className="text-muted">{empty}</p>}
                  <ul className="grid gap-2">
                    {own.map((card) => {
                      const station = stations.get(card.station_id);
                      return station && <Task key={card.id} card={card} station={station} showProject={active === null} />;
                    })}
                  </ul>
                </section>
              );
            })}
            <section aria-label="Avance" className={cx(visible('progress'), 'md:col-span-3 xl:col-span-1')}>
              <h2 className="flex min-h-control items-center text-title font-bold max-md:hidden">Avance</h2>
              <div className="grid gap-6 md:max-xl:grid-cols-3">
                {shown.map((name) => {
                  const own = [...stations.values()].filter((s) => s.project === name);
                  return (
                    <div key={name}>
                      <h3 className="mb-2 flex items-center gap-3 font-bold">
                        <Formation total={own.length} lit={own.filter((s) => s.unread > 0).length} />
                        <span className="min-w-0 flex-1 wrap-anywhere">{name}</span>
                        <span className="text-small font-normal text-muted">{plural(own.length, 'agente', 'agentes')}</span>
                      </h3>
                      <ul className="grid gap-3">
                        {own.map((s) => (
                          <AgentProgress key={s.id} board={board} station={s} />
                        ))}
                      </ul>
                    </div>
                  );
                })}
              </div>
            </section>
          </div>
        </>
      )}
    </Screen>
  );
}
