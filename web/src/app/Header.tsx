import { clsx } from 'clsx';
import { Moon, SlidersHorizontal } from 'lucide-react';
import { useState } from 'react';
import { Button } from '../components/Button';
import { Logo } from '../components/Logo';
import { StatusTag } from '../components/Status';
import { Tabs } from '../components/Tabs';
import { formatTime } from '../lib/format';
import type { Board, Filter } from '../lib/types';
import { Filters } from './Filters';

export type Tab = 'tablero' | 'decisiones' | 'ajustes';

type Props = {
  board?: Board;
  tab: Tab;
  filter: Filter;
  counts: { doing: number; todo: number; done: number; pending: number };
  onTab: (tab: Tab) => void;
  onFilter: (filter: Filter) => void;
};

export function Header({ board, tab, filter, counts, onTab, onFilter }: Props) {
  const [filtersOpen, setFiltersOpen] = useState(false);
  const filterable = tab !== 'ajustes' && !!board?.stations.length;
  const active = [filter.project, filter.station, filter.host].filter(Boolean).length;

  return (
    <header className="sticky top-0 z-30 border-b border-hairline bg-surface">
      <div className="mx-auto flex max-w-7xl flex-wrap items-center gap-x-4 px-4 pt-2 md:px-6">
        <img src="/simbolo.svg" alt="" className="h-8 w-auto md:hidden" />
        <Logo className="h-8 w-auto max-md:hidden" />
        <h1 className="sr-only">Coord</h1>
        <div className="min-w-0 flex-1 text-xs leading-tight tabular-nums md:flex-none">
          {board && (
            <>
              <p className="font-semibold">Próximo reporte {formatTime(board.clock.next, board.tz, board.now)}</p>
              <p className="flex flex-wrap items-center gap-x-2 text-muted">
                {board.updated_at ? `Actualizado ${formatTime(board.updated_at, board.tz, board.now)}` : 'Sin reportes todavía'}
                {board.clock.quiet && <StatusTag tone="warn" icon={Moon} label="No disponible" />}
              </p>
            </>
          )}
        </div>
        {board && (
          <p className="text-xs text-muted tabular-nums max-md:hidden">
            <b className="text-ink">{counts.doing}</b> en marcha · <b className="text-ink">{counts.todo}</b> por hacer ·{' '}
            <b className="text-ink">{counts.done}</b> {counts.done === 1 ? 'terminada' : 'terminadas'}
            <span className="max-lg:hidden"> · <b className="text-ink">{counts.pending}</b> por responder</span>
          </p>
        )}
        <div className="flex w-full flex-wrap items-center justify-between gap-x-4 md:min-h-12">
          <Tabs<Tab>
            label="Secciones"
            value={tab}
            onValueChange={onTab}
            items={[
              { value: 'tablero', label: 'Tablero' },
              { value: 'decisiones', label: 'Decisiones', badge: counts.pending, badgeLabel: 'sin responder' },
              { value: 'ajustes', label: 'Ajustes' },
            ]}
          />
          {filterable && (
            <>
              <Button
                variant="ghost"
                className="-mr-3 min-w-11 md:hidden"
                aria-expanded={filtersOpen}
                aria-label={active > 0 ? `Filtrar (${active} puestos)` : 'Filtrar'}
                title="Filtrar"
                onClick={() => setFiltersOpen(!filtersOpen)}
              >
                <SlidersHorizontal aria-hidden className="size-4" />
                {active > 0 && active}
              </Button>
              <div className={clsx('w-full py-1 md:block md:w-auto', !filtersOpen && 'hidden')}>
                <Filters board={board!} filter={filter} onChange={onFilter} />
              </div>
            </>
          )}
        </div>
      </div>
    </header>
  );
}
