import { Toaster as Sonner } from 'sonner';

export { toast } from 'sonner';

// Se arma con las piezas del sistema; `unstyled` quita el aspecto propio de sonner.
const button = '!inline-flex !min-h-11 shrink-0 !items-center !rounded-md !border !border-line !bg-surface !px-3 !text-sm !font-medium !text-ink hover:!bg-raised md:!min-h-9';

/** Aviso breve abajo de la pantalla. Se monta una sola vez. */
export function Toaster() {
  return (
    <Sonner
      position="bottom-center"
      // Tiempo para arrepentirse con «Deshacer».
      duration={8000}
      toastOptions={{
        unstyled: true,
        classNames: {
          toast: 'flex w-(--width) items-center gap-3 rounded-md border border-hairline bg-surface p-3 font-sans text-sm text-ink shadow-lg',
          title: 'font-medium',
          description: 'text-xs text-muted',
          content: 'min-w-0 flex-1 [overflow-wrap:anywhere]',
          error: '!border-danger [&_[data-icon]]:text-danger',
          success: '[&_[data-icon]]:text-ok',
          actionButton: button,
          cancelButton: button,
        },
      }}
    />
  );
}
