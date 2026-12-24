import { clsx } from 'clsx';
import { useState } from 'react';
import { Button } from './Button';

/** Texto de un agente: entero si es corto; si no, tres renglones y «Ver más». */
export function LongText({ children, className }: { children: string; className?: string }) {
  const [open, setOpen] = useState(false);
  const long = children.length > 160;
  return (
    <>
      <p className={clsx(className, long && !open && 'line-clamp-3')}>{children}</p>
      {long && (
        <Button variant="link" aria-expanded={open} onClick={() => setOpen(!open)} className="-my-2 self-start">
          {open ? 'Ver menos' : 'Ver más'}
        </Button>
      )}
    </>
  );
}
