import { CircleCheck, CirclePlay, ListTodo } from 'lucide-react';
import { AnimatePresence } from 'motion/react';
import { Item } from '../components/Item';
import type { Card as CardData, CardColumn, Host, Station } from '../lib/types';
import { Card } from './Card';

const columns: { col: CardColumn; title: string; none: string; icon: typeof ListTodo; color: string }[] = [
  { col: 'doing', title: 'En marcha', none: 'Nada en marcha', icon: CirclePlay, color: 'text-info' },
  { col: 'todo', title: 'Por hacer', none: 'Nada por hacer', icon: ListTodo, color: 'text-muted' },
  { col: 'done', title: 'Terminado', none: 'Nada terminado', icon: CircleCheck, color: 'text-ok' },
];

// Primero lo importante sin leer; lo leído, al final.
const rank = (card: CardData) => (card.read_at ? 2 : card.important ? 0 : 1);

type Props = { cards: CardData[]; stations: Map<number, Station>; hosts: Host[]; shared: Set<string> };

export function Kanban({ cards, stations, hosts, shared }: Props) {
  if (cards.length === 0) return <p className="text-muted">Sin tarjetas por ahora.</p>;
  return (
    <div className="grid items-start gap-4 md:grid-cols-3">
      {columns.map(({ col, title, none, icon: Icon, color }) => {
        const list = cards.filter((c) => c.col === col).sort((a, b) => rank(a) - rank(b));
        return (
          <section key={col} className={`flex min-w-0 flex-col gap-2 ${list.length === 0 ? 'max-md:hidden' : ''}`}>
            <h3 className="flex items-center gap-2 text-xs font-semibold">
              <Icon aria-hidden className={`size-4 ${color}`} />
              {title}
              <span className="font-normal text-muted tabular-nums">{list.length}</span>
            </h3>
            {list.length === 0 && <p className="text-xs text-muted">{none}</p>}
            <ul className="flex flex-col gap-2">
              <AnimatePresence initial={false}>
                {list.map((card) => {
                  const station = stations.get(card.station_id)!;
                  return (
                    <Item key={card.id}>
                      <Card
                        card={card}
                        station={station}
                        host={shared.has(station.section) ? hosts.find((h) => h.id === station.host_id) : undefined}
                        detail={shared.has(station.section)}
                      />
                    </Item>
                  );
                })}
              </AnimatePresence>
            </ul>
          </section>
        );
      })}
    </div>
  );
}
