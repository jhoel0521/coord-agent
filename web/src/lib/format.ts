import type { LastEvent, StationStatus } from './types';

const LOCALE = 'es';
const clockFormat = new Intl.DateTimeFormat(LOCALE, { hour: '2-digit', minute: '2-digit', hourCycle: 'h23' });
const dayFormat = new Intl.DateTimeFormat(LOCALE, { weekday: 'long', day: 'numeric', month: 'long' });
const shortDay = new Intl.DateTimeFormat(LOCALE, { day: 'numeric', month: 'short' });
const yearDay = new Intl.DateTimeFormat(LOCALE, { day: 'numeric', month: 'long', year: 'numeric' });
const decimal = new Intl.NumberFormat(LOCALE, { maximumFractionDigits: 1 });

export const plural = (n: number, one: string, many: string): string => `${n} ${n === 1 ? one : many}`;

/** El servidor cuenta lo sin leer hasta 100: desde ahí no se sabe cuánto más hay. */
export const howMany = (n: number): string => (n > 99 ? 'más de 99' : String(n));

export const timeOf = (at: string | number): string => clockFormat.format(new Date(at));

function daysAgo(at: string | number): number {
  const midnight = (d: Date): number => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  return Math.round((midnight(new Date()) - midnight(new Date(at))) / 86_400_000);
}

export function dayOf(at: string): string {
  const days = daysAgo(at);
  if (days === 0) return 'Hoy';
  if (days === 1) return 'Ayer';
  const date = new Date(at);
  return date.getFullYear() === new Date().getFullYear() ? dayFormat.format(date) : yearDay.format(date);
}

/** Para listas: la hora si es de hoy; si no, el día. */
export function shortWhen(at: string): string {
  const days = daysAgo(at);
  if (days === 0) return timeOf(at);
  if (days === 1) return 'Ayer';
  return shortDay.format(new Date(at));
}

/** Día y hora completos. */
export function fullWhen(at: string): string {
  const days = daysAgo(at);
  const day = days === 0 ? 'hoy' : days === 1 ? 'ayer' : shortDay.format(new Date(at));
  return `${day} a las ${timeOf(at)}`;
}

export function duration(seconds: number): string {
  if (seconds < 60) return 'menos de 1 min';
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return minutes % 60 && hours < 6 ? `${hours} h ${minutes % 60} min` : `${hours} h`;
  return plural(Math.floor(hours / 24), 'día', 'días');
}

export function ago(at: string): string {
  const seconds = Math.max(0, (Date.now() - new Date(at).getTime()) / 1000);
  return seconds < 60 ? 'hace un momento' : `hace ${duration(seconds)}`;
}

export const gigas = (mb: number): string => `${decimal.format(mb / 1024)} GB`;
export const memory = (mb: number): string => (mb < 1024 ? `${Math.round(mb)} MB` : gigas(mb));
export const percent = (n: number): string => `${Math.round(n)} %`;

const TOOLS: Record<string, string> = {
  'claude-code': 'Claude Code',
  codex: 'Codex',
  antigravity: 'Antigravity',
  agy: 'Antigravity',
  gemini: 'Gemini',
  opencode: 'OpenCode',
  cursor: 'Cursor',
  monitor: 'Monitor de la PC',
};

export function toolName(tool: string): string {
  return TOOLS[tool] ?? tool.charAt(0).toUpperCase() + tool.slice(1).replaceAll('-', ' ');
}

const SYSTEMS: Record<string, string> = { linux: 'Linux', windows: 'Windows', macos: 'Mac', darwin: 'Mac' };
export const systemName = (os: string | null): string => (os ? (SYSTEMS[os.toLowerCase()] ?? os) : 'Sistema sin datos');

export const STATUS: Record<StationStatus, string> = {
  working: 'Trabajando',
  waiting: 'Espera su respuesta',
  blocked: 'Bloqueado',
  idle: 'Sin tareas',
  done: 'Terminó',
};

/** «Usted: …», «Pregunta: …»: qué pasó por última vez, en un renglón. */
export function lastLine(event: LastEvent): string {
  const text = event.excerpt.replace(/\s+/g, ' ').trim();
  switch (event.kind) {
    case 'message':
      return event.author === 'person' ? `Usted: ${text}` : text;
    case 'task':
      return `Usted dio una tarea: ${text}`;
    case 'task_declined':
      return `No puede hacer la tarea: ${text}`;
    case 'question':
      return `Pregunta: ${text}`;
    case 'answer':
      return `Usted respondió: ${text}`;
    case 'applied':
      return `Resultado: ${text}`;
    case 'card_started':
      return `Empezó: ${text}`;
    case 'card_done':
      return `Terminó: ${text}`;
    case 'card_important':
      return `Importante: ${text}`;
    case 'card_read':
      return `Usted leyó: ${text}`;
    case 'card_unread':
      return `Usted volvió a dejar sin leer: ${text}`;
    case 'note':
      return `Nota: ${text}`;
    case 'blocked':
      return `Bloqueado: ${text}`;
    case 'test_killed':
      return `Prueba cortada: ${text}`;
  }
}

export const letters = (text: string): number => [...text].length;

/** Solo enlaces web: un agente podría mandar otra cosa. */
export const safeUrl = (url: string | null | undefined): string | null => (url && /^https?:\/\//i.test(url) ? url : null);
