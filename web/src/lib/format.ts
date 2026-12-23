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

/** 0 a 100; null si todavía no hay total. */
export function percent(done: number, total: number): number | null {
  if (total <= 0) return null;
  return Math.min(100, Math.max(0, Math.round((done / total) * 100)));
}

/** Una PC sin señales: 75 minutos sin dar noticias. */
export function noSignal(seenAt: string | null, now: string): boolean {
  return seenAt === null || Date.parse(now) - Date.parse(seenAt) >= 75 * 60_000;
}

const tools: Record<string, string> = {
  'claude-code': 'Claude Code', claude: 'Claude Code', codex: 'Codex', opencode: 'OpenCode', gemini: 'Gemini',
};
const systems: Record<string, string> = { windows: 'Windows', linux: 'Linux', macos: 'macOS', darwin: 'macOS' };

/** Nombre para mostrar de una herramienta; una desconocida se ve como llega. */
export function toolName(tool: string): string {
  return tools[tool.toLowerCase()] ?? tool;
}

export function osName(os: string): string {
  return systems[os.toLowerCase()] ?? os;
}
