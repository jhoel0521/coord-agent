import { X } from 'lucide-react';
import { Dialog as Radix } from 'radix-ui';
import type { ReactNode } from 'react';
import { Button } from './Button';

export type DialogProps = {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: string;
  children?: ReactNode;
};

export function Dialog({ open, onClose, title, description, children }: DialogProps) {
  return (
    <Radix.Root open={open} onOpenChange={(next) => !next && onClose()}>
      <Radix.Portal>
        <Radix.Overlay className="fixed inset-0 z-40 bg-black/60" />
        <Radix.Content
          {...(description ? {} : { 'aria-describedby': undefined })}
          className="fixed top-1/2 left-1/2 z-50 flex max-h-[calc(100dvh-32px)] w-[calc(100vw-32px)] max-w-lg -translate-x-1/2 -translate-y-1/2 flex-col gap-4 overflow-y-auto overscroll-contain rounded-lg border border-hairline bg-surface p-4 text-ink shadow-lg md:p-6"
        >
          <div className="flex items-start justify-between gap-3">
            <Radix.Title className="min-w-0 text-base font-semibold [overflow-wrap:anywhere]">{title}</Radix.Title>
            {/* Los márgenes negativos alinean la cruz con el borde del contenido sin achicar lo que se toca. */}
            <Radix.Close asChild>
              <Button variant="ghost" aria-label="Cerrar" className="-my-2 -mr-3 w-11 shrink-0 !px-0 md:-my-1.5 md:-mr-2.5 md:w-9">
                <X aria-hidden className="size-4" />
              </Button>
            </Radix.Close>
          </div>
          {description && <Radix.Description className="text-muted [overflow-wrap:anywhere]">{description}</Radix.Description>}
          {children}
        </Radix.Content>
      </Radix.Portal>
    </Radix.Root>
  );
}
