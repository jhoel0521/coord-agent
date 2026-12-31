import type { HostDetail, Lease } from './types';

// El idioma va fijo: en varios países el navegador usaría punto decimal.

/** "14:30" en la zona `tz`; si no es el día de `now`, "22 dic, 14:30". */
export function formatTime(iso: string, tz: string, now?: string): string {
  const day = (value: string) =>
    new Intl.DateTimeFormat('es', { timeZone: tz, day: 'numeric', month: 'short' }).format(new Date(value));
  const time = new Intl.DateTimeFormat('es', {
    timeZone: tz, hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
  }).format(new Date(iso));
  return now !== undefined && day(iso) !== day(now) ? `${day(iso)}, ${time}` : time;
}

/** Se compara con `board.now`, no con el reloj del dispositivo. */
export function timeAgo(iso: string, now: string): string {
  const minutes = Math.floor((Date.parse(now) - Date.parse(iso)) / 60_000);
  if (minutes < 1) return 'hace un momento';
  if (minutes < 60) return `hace ${minutes} min`;
  if (minutes < 24 * 60) return `hace ${Math.floor(minutes / 60)} h`;
  const days = Math.floor(minutes / (24 * 60));
  return days === 1 ? 'hace 1 día' : `hace ${days} días`;
}

/** 4096 → "4,0 GB" */
export function formatGb(mb: number): string {
  const gb = new Intl.NumberFormat('es', { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(mb / 1024);
  return `${gb} GB`;
}

/** 300 → "300 MB"; desde 1 GB, como `formatGb`. */
export function formatMemory(mb: number): string {
  return mb < 1024 ? `${Math.round(mb)} MB` : formatGb(mb);
}

/** 12.5 → "12,5 %" */
export function formatPercent(value: number): string {
  return `${new Intl.NumberFormat('es', { maximumFractionDigits: 1 }).format(value)} %`;
}

/** 4800 → "1 h 20 min" */
function formatMinutes(seconds: number): string {
  const minutes = Math.max(1, Math.round(seconds / 60));
  if (minutes < 60) return `${minutes} min`;
  return [`${Math.floor(minutes / 60)} h`, minutes % 60 > 0 && `${minutes % 60} min`].filter(Boolean).join(' ');
}

/** Cuánto lleva y cuánto le falta a una prueba en marcha; null si el servidor no lo manda. */
export function leaseTime({ elapsed_s, remaining_s, estimate }: Lease): string | null {
  const elapsed = elapsed_s == null ? null : elapsed_s < 60 ? 'Lleva menos de 1 min' : `Lleva ${formatMinutes(elapsed_s)}`;
  const left = () => {
    if (estimate === 'past') return 'debería terminar pronto';
    if (estimate === 'slow') return 'tarda más de lo normal';
    if (estimate === 'none') return 'tiempo restante: sin datos todavía';
    if (estimate !== 'ok' || remaining_s == null) return null;
    const minutes = Math.round(remaining_s / 60);
    return minutes >= 2 && minutes < 60 ? `le faltan unos ${minutes} min` : `le falta cerca de ${formatMinutes(remaining_s)}`;
  };
  return [elapsed, left()].filter(Boolean).join(' · ') || null;
}

/** 0 a 100; null si todavía no hay total. */
export function percent(done: number, total: number): number | null {
  if (total <= 0) return null;
  return Math.min(100, Math.max(0, Math.round((done / total) * 100)));
}

/** Una PC sin señales: 75 minutos sin dar noticias. */
export function noSignal(seenAt: string | null, now: string): boolean {
  return seenAt === null || Date.parse(now) - Date.parse(seenAt) >= 75 * 60_000;
}

export type MonitorState = 'off' | 'waiting' | 'active' | 'silent';

/** Los datos del monitor vencen a los 10 minutos. */
export function monitorState({ monitor, tasks_at }: Pick<HostDetail, 'monitor' | 'tasks_at'>, now: string): MonitorState {
  if (!monitor) return 'off';
  if (!tasks_at) return 'waiting';
  return Date.parse(now) - Date.parse(tasks_at) < 10 * 60_000 ? 'active' : 'silent';
}

const tools: Record<string, string> = {
  'claude-code': 'Claude Code', claude: 'Claude Code', codex: 'Codex', opencode: 'OpenCode', gemini: 'Gemini',
  monitor: 'Monitor de la PC',
};
const systems: Record<string, string> = { windows: 'Windows', linux: 'Linux', macos: 'macOS', darwin: 'macOS' };

/** Nombre para mostrar de una herramienta; una desconocida se ve como llega. */
export function toolName(tool: string): string {
  return tools[tool.toLowerCase()] ?? tool;
}

export function osName(os: string): string {
  return systems[os.toLowerCase()] ?? os;
}
