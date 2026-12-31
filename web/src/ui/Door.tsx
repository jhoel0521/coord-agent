import type { ReactNode } from 'react';
import { CoordLogo, Fleet } from './Arrow';

/** Las pantallas que se ven antes del menú: entrar y aprobar una PC. */
export function Door({ title, leaving = false, children }: { title: string; leaving?: boolean; children: ReactNode }) {
  return (
    <div className="flex h-full flex-col bg-shell md:grid md:grid-cols-[minmax(0,1.15fr)_minmax(0,1fr)]">
      <div className="door safe-top relative h-44 shrink-0 overflow-hidden text-shell-text md:h-full">
        <Fleet leaving={leaving} className="absolute inset-y-0 right-0 h-full w-1/2 md:w-full md:px-10 md:py-24" />
        <div className="safe-x relative flex h-full flex-col justify-end pb-8 md:justify-between md:p-10">
          <CoordLogo onShell className="h-11 w-auto self-start md:h-12" />
          <p className="hidden text-title font-medium md:block">Todos sus agentes, un solo tablero</p>
        </div>
      </div>
      <div className="scroller safe-x safe-bottom grid flex-1 items-start justify-items-center rounded-t-lg bg-surface md:h-full md:items-center md:rounded-none">
        <div className="w-full max-w-sm py-8">
          <h1 className="mb-6 text-display font-bold">{title}</h1>
          <div className="grid gap-5">{children}</div>
        </div>
      </div>
    </div>
  );
}
