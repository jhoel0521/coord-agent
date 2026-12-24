import { TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';
import { Button } from './Button';

export function EmptyState({ children, action }: { children: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center gap-3 rounded-md border border-dashed border-hairline px-3 py-4 text-center text-muted">
      <p className="max-w-[65ch] [overflow-wrap:anywhere]">{children}</p>
      {action}
    </div>
  );
}

/** `centered`: en las pantallas de un solo eje central. */
export type ErrorNoticeProps = { error: Error | string; onRetry?: () => void; centered?: boolean };

export function ErrorNotice({ error, onRetry, centered }: ErrorNoticeProps) {
  const text = typeof error === 'string' ? error : error.message;
  // El ícono va dentro del renglón: así sigue en el eje aunque el texto ocupe dos.
  if (centered) {
    return (
      <div role="alert" className="flex flex-col items-center gap-3 rounded-md border border-danger bg-surface p-3 text-center">
        <p className="text-balance [overflow-wrap:anywhere]">
          <TriangleAlert aria-hidden className="mr-1 inline size-4 align-[-3px] text-danger" />{text}
        </p>
        {onRetry && <Button onClick={onRetry}>Reintentar</Button>}
      </div>
    );
  }
  return (
    <div role="alert" className="flex flex-wrap items-center gap-3 rounded-md border border-danger bg-surface p-3 text-left">
      <div className="flex min-w-56 flex-1 items-start gap-2">
        <TriangleAlert aria-hidden className="h-[1lh] w-4 shrink-0 text-danger" />
        <p className="min-w-0 [overflow-wrap:anywhere]">{text}</p>
      </div>
      {onRetry && <Button onClick={onRetry}>Reintentar</Button>}
    </div>
  );
}
