import { clsx } from 'clsx';
import {
  Ban, CircleCheck, CircleMinus, CirclePlay, ClockAlert, Hourglass, type LucideIcon, OctagonAlert, Scissors, WifiOff,
} from 'lucide-react';
import type { Lease, StationStatus as Status } from '../lib/types';

export type Tone = 'ok' | 'warn' | 'danger' | 'info' | 'muted';

const tones: Record<Tone, string> = {
  ok: 'text-ok', warn: 'text-warn', danger: 'text-danger', info: 'text-info', muted: 'text-muted',
};

export type StatusTagProps = { tone: Tone; icon: LucideIcon; label: string };

export function StatusTag({ tone, icon: Icon, label }: StatusTagProps) {
  return (
    <span className={clsx('inline-flex items-center gap-1 rounded-sm border border-current px-1.5 py-0.5 text-xs font-medium whitespace-nowrap', tones[tone])}>
      <Icon aria-hidden className="size-3.5" />
      {label}
    </span>
  );
}

const station: Record<Status, StatusTagProps> = {
  working: { tone: 'info', icon: CirclePlay, label: 'En marcha' },
  waiting: { tone: 'warn', icon: Hourglass, label: 'En espera' },
  blocked: { tone: 'danger', icon: OctagonAlert, label: 'Bloqueado' },
  idle: { tone: 'muted', icon: CircleMinus, label: 'Sin tareas' },
  done: { tone: 'ok', icon: CircleCheck, label: 'Terminado' },
};

/** Si está atrasado muestra las dos etiquetas: la de su estado y «Atrasado». */
export function StationStatus({ status, late = false }: { status: Status; late?: boolean }) {
  return (
    <span className="inline-flex flex-wrap gap-1">
      <StatusTag {...station[status]} />
      {late && <StatusTag tone="warn" icon={ClockAlert} label="Atrasado" />}
    </span>
  );
}

const lease: Record<Lease['status'], StatusTagProps> = {
  queued: { tone: 'warn', icon: Hourglass, label: 'En espera' },
  running: { tone: 'info', icon: CirclePlay, label: 'En marcha' },
  finished: { tone: 'ok', icon: CircleCheck, label: 'Terminado' },
  killed: { tone: 'danger', icon: Scissors, label: 'Cortado' },
  cancelled: { tone: 'muted', icon: Ban, label: 'Cancelado' },
  expired: { tone: 'warn', icon: ClockAlert, label: 'Vencido' },
  lost: { tone: 'warn', icon: WifiOff, label: 'Sin señales' },
};

export function LeaseStatus({ lease: { status, exit_code } }: { lease: Pick<Lease, 'status' | 'exit_code'> }) {
  if (status === 'finished' && exit_code) return <StatusTag tone="danger" icon={OctagonAlert} label="Falló" />;
  return <StatusTag {...lease[status]} />;
}
