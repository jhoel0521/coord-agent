import { Dialog } from '../components/Dialog';
import type { Board } from '../lib/types';

export type SettingsProps = { board: Board; open: boolean; onClose: () => void };

export function Settings({ open, onClose }: SettingsProps) {
  return (
    <Dialog open={open} onClose={onClose} title="Ajustes">
      <p className="text-muted">Los ajustes todavía no están armados.</p>
    </Dialog>
  );
}
