import { useEffect, useState } from 'react';
import { useStore } from '../lib/store';
import { toastStore } from '../lib/toast';
import { CheckCircleIcon, WarningCircleIcon, XIcon } from './icons';

const SHOWN = 9_000;

/** Va dentro de un contenedor con posición, sobre su borde de abajo: nunca tapa el menú ni la caja de escribir. */
export function Toasts() {
  const toast = useStore(toastStore);
  const [held, setHeld] = useState(false);
  useEffect(() => {
    if (!toast || held) return;
    const timer = setTimeout(() => toastStore.set(null), SHOWN);
    return () => clearTimeout(timer);
  }, [toast, held]);
  const Glyph = toast?.tone === 'error' ? WarningCircleIcon : CheckCircleIcon;
  return (
    <div
      role="status"
      className="pointer-events-none absolute inset-x-0 bottom-0 z-20 flex justify-center px-3 pb-3"
      onPointerEnter={() => setHeld(true)}
      onPointerLeave={() => setHeld(false)}
      onFocus={() => setHeld(true)}
      onBlur={() => setHeld(false)}
    >
      {toast && (
        <div
          key={toast.id}
          className="appear pointer-events-auto w-full max-w-md rounded-lg bg-text py-1 pr-1 pl-4 text-bg shadow-float"
        >
          <div className="flex items-start gap-3">
            <Glyph size={20} weight="bold" aria-hidden className="mt-2.5 shrink-0" />
            <p className="min-w-0 flex-1 py-2 leading-snug">{toast.text}</p>
            <button
              type="button"
              aria-label="Cerrar aviso"
              onClick={() => toastStore.set(null)}
              className="grid size-control shrink-0 place-items-center rounded-md focus-visible:-outline-offset-4 focus-visible:outline-bg"
            >
              <XIcon size={20} aria-hidden />
            </button>
          </div>
          {toast.actions.length > 0 && (
            <div className="-mt-1 flex justify-end gap-2">
              {toast.actions.map(({ label, run }) => (
                <button
                  key={label}
                  type="button"
                  onClick={() => {
                    toastStore.set(null);
                    run();
                  }}
                  className="min-h-control rounded-md px-4 font-bold underline underline-offset-4 focus-visible:-outline-offset-4 focus-visible:outline-bg"
                >
                  {label}
                </button>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
