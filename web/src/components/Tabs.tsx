import { clsx } from 'clsx';
import { Button } from './Button';

export type TabItem<T extends string = string> = {
  value: T;
  label: string;
  /** Lo que espera a la persona; 0 no se muestra. */
  badge?: number;
  /** Lo que el número cuenta, para lectores de pantalla: «sin responder». */
  badgeLabel?: string;
  disabled?: boolean;
};

export type TabsProps<T extends string> = {
  /** Nombre del grupo para lectores de pantalla. */
  label: string;
  value: T;
  onValueChange: (value: T) => void;
  items: TabItem<T>[];
  className?: string;
};

/** Pestañas que cambian de pantalla: la elegida lleva raya y `aria-current`. */
export function Tabs<T extends string>({ label, value, onValueChange, items, className }: TabsProps<T>) {
  return (
    <nav aria-label={label} className={clsx('flex gap-6', className)}>
      {items.map((item) => {
        const current = item.value === value;
        return (
          <Button
            key={item.value}
            variant="ghost"
            disabled={item.disabled}
            aria-current={current ? 'page' : undefined}
            onClick={() => onValueChange(item.value)}
            // Sin relleno a los lados: la raya mide lo que mide el texto y empieza en el eje.
            className={clsx(
              '!min-w-0 !rounded-none !border-x-0 !border-t-0 !border-b-2 !px-0 not-disabled:hover:!bg-transparent not-disabled:active:!bg-transparent',
              current ? '!border-b-ink font-semibold' : '!text-muted not-disabled:hover:!text-ink',
            )}
          >
            {item.label}
            {!!item.badge && (
              <span className="min-w-5 rounded-sm bg-accent px-1 text-center text-xs font-semibold text-on-accent">
                {item.badge}{item.badgeLabel && <span className="sr-only"> {item.badgeLabel}</span>}
              </span>
            )}
          </Button>
        );
      })}
    </nav>
  );
}
