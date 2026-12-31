import { hostName } from '../lib/board';
import { memory } from '../lib/format';
import { projectsOf } from '../lib/pending';
import { Link } from '../lib/router';
import type { Board } from '../lib/types';
import { Formation } from '../ui/Arrow';

/** Cómo va todo, al costado y solo con lugar de sobra. En pantallas chicas eso mismo está en Tablero y PCs. */
export function Overview({ board }: { board: Board }) {
  if (!board.stations.length) return null;
  const busy = board.leases.filter((l) => l.status === 'running');
  return (
    <aside aria-label="Cómo va todo" className="hidden content-start gap-8 border-l border-hairline pl-8 xl:grid">
      {projectsOf(board).map((project) => {
        const stations = board.stations.filter((s) => s.project === project);
        const doing = board.cards.filter((c) => c.col === 'doing' && stations.some((s) => s.id === c.station_id));
        return (
          <section key={project}>
            <Link href={`/tablero?proyecto=${encodeURIComponent(project)}`} className="-mx-2 flex min-h-control items-center gap-3 rounded-md px-2 hover:bg-raised">
              <Formation total={stations.length} lit={stations.filter((s) => s.unread > 0).length} />
              <h2 className="font-bold">{project}</h2>
            </Link>
            <ul className="mt-1 grid gap-2">
              {doing.slice(0, 4).map((card) => (
                <li key={card.id} className="leading-snug">
                  {card.title}
                  <span className="block text-small text-muted">{stations.find((s) => s.id === card.station_id)?.section}</span>
                </li>
              ))}
              {doing.length === 0 && <li className="text-muted">Sin tareas en marcha</li>}
              {doing.length > 4 && <li className="text-small text-muted">Y {doing.length - 4} más en el tablero</li>}
            </ul>
          </section>
        );
      })}
      {busy.length > 0 && (
        <section>
          <h2 className="font-bold">Pruebas en marcha</h2>
          <ul className="mt-1 grid gap-2">
            {busy.map((lease) => (
              <li key={lease.id} className="leading-snug">
                {lease.label}
                <span className="block text-small text-muted">
                  {hostName(board, lease.host_id)} · {memory(lease.used_mb ?? lease.ram_mb)}
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}
    </aside>
  );
}
