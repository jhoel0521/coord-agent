import { CheckCheck, ChevronDown, ChevronRight, MessageCircleQuestion } from 'lucide-react';
import { useState } from 'react';
import { Button } from '../components/Button';
import { ProgressBar } from '../components/ProgressBar';
import { StatusTag } from '../components/Status';
import type { Board, Card, Station } from '../lib/types';
import { Agent } from './Agent';
import { useRead } from './Card';
import { Kanban } from './Kanban';

type Props = {
  name: string;
  board: Board;
  stations: Station[];
  cards: Card[]; // solo las que se muestran
  pending: number; // decisiones sin responder
};

/** Un sí/no que el navegador recuerda; empieza en no. */
function useRemembered(key: string) {
  const [on, setOn] = useState(() => {
    try {
      return localStorage.getItem(key) === '1';
    } catch {
      return false;
    }
  });
  const toggle = () => {
    setOn(!on);
    try {
      localStorage.setItem(key, on ? '0' : '1');
    } catch {
      // Sin almacenamiento (modo privado) solo no se recuerda.
    }
  };
  return [on, toggle] as const;
}

export function Project({ name, board, stations, cards, pending }: Props) {
  const [closed, toggle] = useRemembered(`coord.plegado.${name}`);
  const [tasks, toggleTasks] = useRemembered(`coord.tareas.${name}`); // solo cuenta en el celular
  const { read, busy } = useRead();

  const unread = cards.filter((c) => c.read_at === null).map((c) => c.id);
  const count = (col: Card['col']) => cards.filter((c) => c.col === col).length;
  const counts = `${count('doing')} en marcha · ${count('todo')} por hacer · ${count('done')} ${count('done') === 1 ? 'terminada' : 'terminadas'}`;
  const done = stations.reduce((sum, s) => sum + s.done, 0);
  const total = stations.reduce((sum, s) => sum + s.total, 0);
  const byId = new Map(stations.map((s) => [s.id, s]));
  // Secciones que usan dos agentes del proyecto (con o sin filtro): ahí la tarjeta dice además PC y herramienta.
  const sections = board.stations.filter((s) => s.project === name).map((s) => s.section);
  const shared = new Set(sections.filter((section, i) => sections.indexOf(section) !== i));
  const Chevron = closed ? ChevronRight : ChevronDown;
  const TasksChevron = tasks ? ChevronDown : ChevronRight;

  return (
    <section className="flex flex-col gap-3 border-t border-hairline pt-3">
      {/* Las mismas columnas que las filas de agentes (Agent.tsx): las barras quedan una debajo de otra. */}
      <div className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-6 gap-y-1 md:grid-cols-[minmax(0,1fr)_auto_20rem] md:border-r md:border-transparent md:pr-3 xl:grid-cols-[minmax(0,1fr)_24rem_14rem_8rem]">
        <div className="col-start-1 row-start-1 flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1">
          <h2 className="max-w-full min-w-0">
            <Button variant="ghost" aria-expanded={!closed} onClick={toggle} className="max-w-full justify-start !px-0">
              {/* El dibujo trae margen propio: así empieza en el borde del bloque. */}
              <Chevron aria-hidden className="-ml-[5px] size-5 shrink-0" />
              <span className="min-w-0 text-left text-xl font-semibold break-words">{name}</span>
            </Button>
          </h2>
          {pending > 0 && <StatusTag tone="accent" icon={MessageCircleQuestion} label={`${pending} por responder`} />}
          <p className="w-full text-xs text-muted tabular-nums max-md:hidden">{counts}</p>
        </div>
        {unread.length > 0 && (
          <Button
            variant="ghost"
            busy={busy}
            onClick={() => void read(unread)}
            aria-label={`Marcar leídas las tarjetas de ${name}`}
            title="Marcar leídas"
            className="col-start-2 row-start-1 -mr-3 self-start justify-self-end max-xl:min-w-11 xl:col-span-2 xl:col-start-3"
          >
            <CheckCheck aria-hidden className="size-4" />
            <span className="max-xl:sr-only">Marcar leídas</span>
          </Button>
        )}
        <div className="col-span-2 row-start-2 max-md:border-x max-md:border-transparent max-md:px-3 md:col-span-1 md:col-start-3 md:row-start-1 xl:col-start-2">
          <ProgressBar done={done} total={total} label={`Avance del proyecto ${name}`} />
        </div>
      </div>

      {!closed && (
        <>
          <ul className="divide-y divide-hairline rounded-lg border border-hairline bg-surface">
            {stations.map((s) => (
              <Agent key={s.id} station={s} host={board.hosts.find((h) => h.id === s.host_id)} tz={board.tz} now={board.now} />
            ))}
          </ul>
          {cards.length > 0 && (
            <Button variant="plain" aria-expanded={tasks} onClick={toggleTasks} className="border border-hairline bg-surface px-3 md:hidden">
              <TasksChevron aria-hidden className="size-4 shrink-0" />
              <span className="min-w-0 flex-1 text-xs tabular-nums">
                <span className="sr-only">Tareas: </span>{counts}
              </span>
            </Button>
          )}
          <div className={cards.length > 0 && !tasks ? 'max-md:hidden' : undefined}>
            <Kanban cards={cards} stations={byId} hosts={board.hosts} shared={shared} />
          </div>
        </>
      )}
    </section>
  );
}
