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

export type ErrorNoticeProps = { error: Error | string; onRetry?: () => void };

export function ErrorNotice({ error, onRetry }: ErrorNoticeProps) {
  return (
    <div role="alert" className="flex flex-wrap items-center gap-3 rounded-md border border-danger bg-surface p-3 text-left">
      <div className="flex min-w-56 flex-1 items-start gap-2">
        <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-danger" />
        <p className="min-w-0 [overflow-wrap:anywhere]">{typeof error === 'string' ? error : error.message}</p>
      </div>
      {onRetry && <Button onClick={onRetry}>Reintentar</Button>}
    </div>
  );
}
