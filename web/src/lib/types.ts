// Tipos del contrato de la API (design.md). Las fechas son ISO 8601 en UTC.

export type StationStatus = 'working' | 'waiting' | 'blocked' | 'idle' | 'done';
export type CardColumn = 'doing' | 'todo' | 'done';
export type LeaseStatus = 'queued' | 'running' | 'finished' | 'killed' | 'cancelled' | 'expired' | 'lost';
export type Mode = 'auto' | 'away' | 'available';

export interface BoardClock {
  quiet: boolean;
  mode: Mode;
  quiet_from: string; // "22:00"
  quiet_to: string;
  next: string;
}

export interface Station {
  id: number;
  host_id: number;
  project: string;
  root: string;
  section: string;
  tool: string;
  provider: string | null;
  model: string | null;
  profile: string | null;
  branch: string | null;
  goal: string;
  status: StationStatus;
  note: string | null;
  done: number;
  total: number;
  reported_at: string | null;
  late: boolean;
  listening?: boolean; // un servidor anterior no lo manda
}

export interface Card {
  id: number;
  station_id: number;
  col: CardColumn;
  important: boolean;
  title: string;
  summary: string | null;
  section: string | null;
  eta: string | null;
  ref: string | null; // enlace solo si empieza con https://
  read_at: string | null;
  updated_at: string;
}

export interface DecisionOption {
  label: string;
  detail?: string | null;
  recommended: boolean;
}

export interface Decision {
  id: number;
  station_id: number;
  question: string;
  context: string | null;
  example: string | null;
  options: DecisionOption[];
  multiple?: boolean; // un servidor anterior no lo manda
  urgent: boolean;
  answer: string | null;
  answered_at: string | null;
  result: string | null;
  applied_at: string | null;
  created_at: string;
}

export interface Credential {
  id: number;
  tool: string;
  last_used_at: string | null;
}

export interface Host {
  id: number;
  name: string;
  os: string;
  ram_total_mb: number | null;
  ram_free_mb: number | null;
  cpu_threads: number | null;
  cpu_pct: number | null;
  temp_c: number | null; // null: sin sensor
  margin_mb: number;
  max_temp: number;
  seen_at: string | null;
  credentials: Credential[];
}

export type TaskGroup = 'tests' | 'agents' | 'system' | 'apps';

/** Los procesos de un mismo programa, sumados. */
export interface HostTask {
  name: string;
  group: TaskGroup;
  count: number;
  ram_mb: number;
  cpu_pct: number;
}

export interface HostDetail extends Pick<Host,
  'id' | 'name' | 'os' | 'ram_total_mb' | 'ram_free_mb' | 'cpu_threads' | 'cpu_pct' | 'temp_c' | 'seen_at'> {
  monitor: boolean;
  tasks_at: string | null;
  disk_free_mb: number | null;
  disk_busy_pct: number | null;
  tasks: HostTask[];
}

export type LeaseEstimate = 'ok' | 'past' | 'slow' | 'none';

export interface Lease {
  id: number;
  host_id: number;
  station_id: number;
  sub: string | null;
  label: string;
  ram_mb: number;
  cpu: number;
  heavy: boolean;
  status: LeaseStatus;
  reason: string | null;
  position: number | null;
  used_mb: number | null;
  peak_mb: number | null;
  exit_code: number | null;
  queued_at: string;
  started_at: string | null;
  ended_at: string | null;
  // Un servidor anterior no manda estos cuatro.
  elapsed_s?: number | null;
  remaining_s?: number | null;
  estimate?: LeaseEstimate | null;
  advanced_by?: 'agent' | 'person' | null;
}

export interface Board {
  now: string;
  tz: string;
  updated_at: string | null;
  push_key: string;
  clock: BoardClock;
  settings?: { project_order?: string[] }; // un servidor anterior no lo manda
  stations: Station[];
  cards: Card[];
  decisions: Decision[];
  hosts: Host[];
  leases: Lease[];
}

// Pedidos de la persona (/api/ui)

export interface Session {
  logged_in: boolean;
}

export interface LoginInput {
  user: string;
  password: string;
}

export interface CardsReadInput {
  ids: number[];
  read: boolean;
}

export interface AnswerInput {
  answer: string;
}

export interface LoginRequest {
  host_name: string;
  os: string;
  tool: string;
  profile: string | null;
  created_at: string;
  pc: 'new' | 'known' | 'name_taken';
}

export interface ResolveLoginInput {
  approve: boolean;
}

export interface SettingsInput {
  mode: Mode;
  quiet_from: string;
  quiet_to: string;
}

export interface ProjectOrderInput {
  projects: string[];
}

export interface HostInput {
  margin_mb: number;
  max_temp: number;
}

export interface PushSubscribeInput {
  endpoint: string;
  keys: { p256dh: string; auth: string };
}

export interface PushUnsubscribeInput {
  endpoint: string;
}

export interface PushTestInput {
  endpoint: string;
}

// Filtro del tablero (no viaja a la API)

export interface Filter {
  project?: string;
  station?: number;
  host?: number;
}

/** El mismo criterio para tarjetas, decisiones y reservas: se filtra por su puesto. */
export function matchesFilter(station: Station, filter: Filter): boolean {
  return (
    (filter.project === undefined || station.project === filter.project) &&
    (filter.station === undefined || station.id === filter.station) &&
    (filter.host === undefined || station.host_id === filter.host)
  );
}
