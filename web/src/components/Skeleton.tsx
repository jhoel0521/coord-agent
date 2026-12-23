import { clsx } from 'clsx';
import type { ReactNode } from 'react';

/** Un hueco con la forma de lo que va a llegar; el tamaño va en `className`. */
export function Skeleton({ className }: { className?: string }) {
  return <div aria-hidden className={clsx('animate-pulse rounded-sm bg-hairline motion-reduce:animate-none', className ?? 'h-4 w-full')} />;
}

/** Envuelve los huecos de una pantalla y avisa a los lectores de pantalla. */
export function Loading({ label = 'Cargando…', className, children }: { label?: string; className?: string; children: ReactNode }) {
  return (
    <div role="status" className={clsx('flex flex-col gap-2', className)}>
      <span className="sr-only">{label}</span>
      {children}
    </div>
  );
}
