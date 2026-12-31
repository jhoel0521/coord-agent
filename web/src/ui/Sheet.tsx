import type { ReactNode } from 'react';
import { useEffect, useId, useRef } from 'react';
import { Button, IconButton } from './Button';
import { cx } from './cx';
import { XIcon } from './icons';

interface SheetProps {
  title: string;
  onClose: () => void;
  children: ReactNode;
  /** `side`: en la computadora sale de la derecha. En el celular siempre sube desde abajo. */
  shape?: 'side' | 'center';
}

export function Sheet({ title, onClose, children, shape = 'center' }: SheetProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => {
    const element = dialog.current;
    element?.showModal();
    return () => element?.close();
  }, []);
  return (
    <dialog
      ref={dialog}
      aria-labelledby={id}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onClick={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
      className={cx(
        'appear fixed inset-x-0 top-auto bottom-0 m-0 max-h-[88dvh] w-full max-w-none overflow-hidden rounded-t-lg bg-surface text-text shadow-float',
        shape === 'side'
          ? 'md:inset-y-0 md:right-0 md:left-auto md:h-dvh md:max-h-none md:w-[24rem] md:rounded-none md:rounded-l-lg'
          : 'md:inset-0 md:m-auto md:h-fit md:w-[28rem] md:rounded-lg',
      )}
    >
      <div className="flex max-h-[88dvh] flex-col md:max-h-dvh">
        <header className="flex items-center gap-2 border-b border-hairline py-2 pr-2 pl-4">
          <h2 id={id} className="flex-1 text-title font-bold">
            {title}
          </h2>
          <IconButton icon={XIcon} label="Cerrar" onClick={onClose} />
        </header>
        <div className="scroller safe-bottom flex-1">{children}</div>
      </div>
    </dialog>
  );
}

interface ConfirmProps {
  title: string;
  text: string;
  action: string;
  busy?: boolean;
  error?: string | null;
  onConfirm: () => void;
  onClose: () => void;
}

export function Confirm({ title, text, action, busy, error, onConfirm, onClose }: ConfirmProps) {
  return (
    <Sheet title={title} onClose={onClose}>
      <div className="grid gap-4 p-4">
        <p>{text}</p>
        {error && (
          <p role="alert" className="font-medium text-danger">
            {error}
          </p>
        )}
        <div className="flex flex-wrap justify-end gap-4">
          <Button onClick={onClose}>Cancelar</Button>
          <Button look="danger" busy={busy} onClick={onConfirm}>
            {action}
          </Button>
        </div>
      </div>
    </Sheet>
  );
}
