export type Id = number;

export type Author = 'person' | 'agent' | 'system';

export type EventKind =
  | 'message'
  | 'task'
  | 'task_declined'
  | 'question'
  | 'answer'
  | 'applied'
  | 'card_started'
  | 'card_done'
  | 'card_important'
  | 'card_read'
  | 'card_unread'
  | 'note'
  | 'blocked'
  | 'test_killed';

export interface Option {
  label: string;
  detail: string | null;
  recommended: boolean;
}

/** Lo que muestra cada hecho además de su título y su texto. Cada tipo trae solo lo suyo. */
export interface EventData {
  decision_id?: Id;
  context?: string | null;
  example?: string | null;
  options?: Option[];
  urgent?: boolean;
  multiple?: boolean;
  closed?: boolean;
  section?: string | null;
  eta?: string | null;
  ref?: string | null;
  important?: boolean;
  lease_id?: Id;
  host?: string;
}

export interface ChatEvent {
  id: Id;
  kind: EventKind;
  author: Author;
  title: string | null;
  text: string | null;
  data: EventData | null;
  reply_to: Id | null;
  at: string;
  delivered_at: string | null;
  answered_at: string | null;
}

export interface Receipt {
  id: Id;
  delivered_at: string | null;
  answered_at: string | null;
}

export interface ChatInfo {
  id: Id;
  project: string;
  section: string;
  tool: string;
  host: string;
  archived_at: string | null;
  read_event_id: Id | null;
}

export interface EventsPage {
  chat: ChatInfo;
  events: ChatEvent[];
  has_older: boolean;
  has_newer: boolean;
  receipts?: Receipt[];
}

export interface LastEvent {
  id: Id;
  kind: EventKind;
  author: Author;
  excerpt: string;
  at: string;
}

export type StationStatus = 'working' | 'waiting' | 'blocked' | 'idle' | 'done';

export interface Station {
  id: Id;
  host_id: Id;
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
  listening: boolean;
  unread: number;
  last_event: LastEvent | null;
}

export type Column = 'doing' | 'todo' | 'done';

export interface Card {
  id: Id;
  station_id: Id;
  col: Column;
  important: boolean;
  title: string;
  summary: string | null;
  section: string | null;
  eta: string | null;
  ref: string | null;
  read_at: string | null;
  updated_at: string | null;
  event_id: Id | null;
  assigned: boolean;
  /** La puso el servidor por una prueba que se cortó. */
  killed: boolean;
}

export interface Decision {
  id: Id;
  station_id: Id;
  question: string;
  context: string | null;
  example: string | null;
  options: Option[];
  urgent: boolean;
  multiple: boolean;
  answer: string | null;
  answered_at: string | null;
  result: string | null;
  applied_at: string | null;
  created_at: string | null;
  event_id: Id | null;
}

export interface UnreadMessage {
  id: Id;
  station_id: Id;
  text: string;
  reply_to: Id | null;
  at: string;
}

export interface Credential {
  id: Id;
  tool: string;
  last_used_at: string | null;
}

export interface Host {
  id: Id;
  name: string;
  os: string | null;
  ram_total_mb: number | null;
  ram_free_mb: number | null;
  cpu_threads: number | null;
  cpu_pct: number | null;
  temp_c: number | null;
  margin_mb: number;
  max_temp: number;
  seen_at: string | null;
  credentials: Credential[];
}

export interface Program {
  name: string;
  group: 'tests' | 'agents' | 'system' | 'apps';
  count: number;
  ram_mb: number;
  cpu_pct: number;
}

export interface HostDetail {
  id: Id;
  monitor: boolean;
  tasks_at: string | null;
  disk_free_mb: number | null;
  disk_busy_pct: number | null;
  tasks: Program[];
}

export interface Lease {
  id: Id;
  host_id: Id;
  station_id: Id;
  sub: string | null;
  label: string;
  ram_mb: number;
  cpu: number;
  heavy: boolean;
  status: 'queued' | 'running' | 'finished' | 'killed' | 'cancelled' | 'expired' | 'lost';
  reason: string | null;
  position: number | null;
  used_mb: number | null;
  peak_mb: number | null;
  exit_code: number | null;
  queued_at: string | null;
  started_at: string | null;
  ended_at: string | null;
  elapsed_s: number | null;
  remaining_s: number | null;
  estimate: 'ok' | 'past' | 'slow' | 'none' | null;
  advanced_by: 'agent' | 'person' | null;
}

export type Mode = 'auto' | 'away' | 'available';

export interface Board {
  now: string;
  tz: string;
  updated_at: string | null;
  push_key: string | null;
  clock: { quiet: boolean; mode: Mode; quiet_from: string; quiet_to: string; next: string };
  settings: { project_order: string[] };
  stations: Station[];
  cards: Card[];
  decisions: Decision[];
  messages: UnreadMessage[];
  hosts: Host[];
  leases: Lease[];
}

export interface ArchivedChat {
  id: Id;
  project: string;
  section: string;
  tool: string;
  host: string;
  archived_at: string;
  last_event: LastEvent | null;
}

export interface SearchResult {
  event_id: Id;
  chat_id: Id;
  project: string;
  section: string;
  tool: string;
  host: string;
  archived: boolean;
  kind: EventKind;
  author: Author;
  excerpt: string;
  at: string;
}

export interface LoginRequest {
  host_name: string;
  os: string;
  tool: string;
  profile: string | null;
  created_at: string | null;
  pc: 'new' | 'known' | 'name_taken';
}
