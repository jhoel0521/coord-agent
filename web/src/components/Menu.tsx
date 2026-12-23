import { clsx } from 'clsx';
import { Check, type LucideIcon } from 'lucide-react';
import { DropdownMenu } from 'radix-ui';
import type { ReactElement } from 'react';

export type MenuItem = {
  label: string;
  onSelect: () => void;
  icon?: LucideIcon;
  checked?: boolean;
  danger?: boolean;
  disabled?: boolean;
};

/** `trigger` debe ser un solo elemento que se pueda tocar, como `<Button>`. */
export type MenuProps = { trigger: ReactElement; items: MenuItem[] };

export function Menu({ trigger, items }: MenuProps) {
  return (
    <DropdownMenu.Root>
      <DropdownMenu.Trigger asChild>{trigger}</DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content
          align="end"
          sideOffset={4}
          collisionPadding={8}
          className="z-50 max-h-(--radix-dropdown-menu-content-available-height) max-w-[calc(100vw-16px)] min-w-44 overflow-y-auto rounded-md border border-hairline bg-raised p-1 text-ink shadow-lg"
        >
          {items.map(({ label, onSelect, icon: Icon, checked, danger, disabled }, index) => (
            <DropdownMenu.Item
              key={index}
              onSelect={onSelect}
              disabled={disabled}
              aria-current={checked || undefined}
              className={clsx(
                'flex min-h-11 items-center gap-2 rounded-sm px-2 text-sm -outline-offset-2 select-none data-disabled:opacity-50 data-highlighted:bg-surface md:min-h-8',
                checked && 'font-semibold',
                danger && 'text-danger',
              )}
            >
              {Icon && <Icon aria-hidden className="size-4 shrink-0" />}
              <span className="min-w-0 flex-1 [overflow-wrap:anywhere]">{label}</span>
              {checked && <Check aria-hidden className="size-4 shrink-0" />}
            </DropdownMenu.Item>
          ))}
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}
