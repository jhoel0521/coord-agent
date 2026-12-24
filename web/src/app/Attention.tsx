import { Check, CheckCheck, ChevronRight, CircleCheck, MessageCircleQuestion, Siren, Star } from 'lucide-react';
import { AnimatePresence } from 'motion/react';
import { Button } from '../components/Button';
import { Item } from '../components/Item';
import { LongText } from '../components/LongText';
import { StatusTag } from '../components/Status';
import { timeAgo, toolName } from '../lib/format';
import type { Card, Decision, Station } from '../lib/types';
import { useRead } from './Card';

export const isOpen = (d: Decision) => d.answered_at === null && d.applied_at === null;

type Props = {
  stations: Map<number, Station>; // solo los que pasan el filtro
  decisions: Decision[];
  cards: Card[];
  now: string;
  unread: number[];
  onOpen: (decisionId: number) => void;
};

export function Attention({ stations, decisions, cards, now, unread, onOpen }: Props) {
  const open = decisions.filter((d) => isOpen(d) && stations.has(d.station_id));
  const important = cards.filter((c) => c.important && c.read_at === null);
  const total = open.length + important.length;

  const markAll = unread.length > 0 && <MarkAll ids={unread} />;

  if (total === 0) {
    return (
      <section className="flex items-center gap-2">
        <CircleCheck aria-hidden className="size-4 shrink-0 text-ok" />
        <p className="flex-1 text-muted">Nada pendiente de su parte.</p>
        {markAll}
      </section>
    );
  }

  const project = (stationId: number) => stations.get(stationId)!.project;
  const projects = [...new Set([...open, ...important].map((x) => project(x.station_id)))]
    // Primero los proyectos con algo urgente; después, por nombre.
    .sort((a, b) => {
      const urgent = (p: string) => Number(open.some((d) => d.urgent && project(d.station_id) === p));
      return urgent(b) - urgent(a) || a.localeCompare(b, 'es');
    });
  const who = (stationId: number) => {
    const s = stations.get(stationId)!;
    return `${s.section} · ${toolName(s.tool)}`;
  };

  return (
    <section aria-labelledby="atencion" className="overflow-hidden rounded-lg border-2 border-accent bg-surface">
      <div className="flex min-h-12 items-center gap-2 border-b border-hairline px-3 py-1">
        <Siren aria-hidden className="size-5 shrink-0 text-accent" />
        <h2 id="atencion" className="flex-1 text-base font-semibold">
          Necesita de usted <span className="text-accent tabular-nums">{total}</span>
        </h2>
        {markAll}
      </div>
      <div className="grid gap-px bg-hairline lg:grid-cols-[repeat(auto-fit,minmax(24rem,1fr))]">
        {projects.map((name) => (
          <div key={name} className="min-w-0 bg-surface py-2">
            <h3 className="px-3 text-xs font-semibold text-muted break-all">{name}</h3>
            <ul>
              <AnimatePresence initial={false}>
                {open
                  .filter((d) => project(d.station_id) === name)
                  .sort((a, b) => Number(b.urgent) - Number(a.urgent) || a.created_at.localeCompare(b.created_at))
                  .map((d) => (
                    <Item key={`d${d.id}`}>
                      <Button variant="plain" onClick={() => onOpen(d.id)} className="!rounded-none gap-3 px-3 py-2">
                        <MessageCircleQuestion aria-hidden className="size-5 shrink-0 self-start text-accent" />
                        <span className="min-w-0 flex-1 break-words">
                          <span className="line-clamp-2 text-sm font-semibold">{d.question}</span>
                          <span className="flex flex-wrap items-center gap-x-2 text-xs text-muted [overflow-wrap:anywhere]">
                            {d.urgent && <StatusTag tone="accent" icon={Siren} label="Urgente" />}
                            {who(d.station_id)} · {timeAgo(d.created_at, now)}
                          </span>
                        </span>
                        <span className="flex shrink-0 items-center text-xs font-semibold text-accent">
                          <span className="max-md:sr-only">Responder</span>
                          <ChevronRight aria-hidden className="-mr-1.5 size-4" />
                        </span>
                      </Button>
                    </Item>
                  ))}
                {important
                  .filter((c) => project(c.station_id) === name)
                  .map((c) => (
                    <Item key={`c${c.id}`} className="flex items-center gap-3 px-3 py-2">
                      <Important card={c} who={who(c.station_id)} />
                    </Item>
                  ))}
              </AnimatePresence>
            </ul>
          </div>
        ))}
      </div>
    </section>
  );
}

/** Cada fila tiene su propio estado: tocar un «Leído» no ocupa los demás. */
function Important({ card, who }: { card: Card; who: string }) {
  const { read, busy } = useRead();
  return (
    <>
      <Star aria-hidden className="size-5 shrink-0 self-start text-accent" />
      <div className="min-w-0 flex-1 break-words">
        <p className="font-semibold">{card.title}</p>
        {card.summary && <LongText className="text-muted">{card.summary}</LongText>}
        <p className="text-xs text-muted">{who}</p>
      </div>
      <Button
        variant="ghost"
        busy={busy}
        onClick={() => void read([card.id])}
        aria-label={`Leído: ${card.title}`}
        title="Marcar como leída"
        className="-mr-2 w-11 shrink-0 !px-0 md:w-9"
      >
        <Check aria-hidden className="size-4" />
      </Button>
    </>
  );
}

function MarkAll({ ids }: { ids: number[] }) {
  const { read, busy } = useRead();
  return (
    <Button busy={busy} onClick={() => void read(ids)} title="Marcar todo como leído" className="shrink-0 max-md:min-w-11">
      <CheckCheck aria-hidden className="size-4" />
      <span className="max-md:sr-only">Marcar todo como leído</span>
    </Button>
  );
}
