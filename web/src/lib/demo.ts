// Datos de ejemplo para revisar la pantalla sin servidor: ?demo en desarrollo.
import { ApiError } from './api';
import type { Board, Card, Decision, HostDetail, HostTask, Lease, LoginRequest, Station } from './types';

const ago = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString();
const nextSlot = () => new Date(Math.ceil((Date.now() + 1000) / 1_800_000) * 1_800_000).toISOString();

const station = (s: Partial<Station> & Pick<Station, 'id' | 'host_id' | 'project' | 'section' | 'goal'>): Station => ({
  root: s.project, tool: 'claude-code', provider: 'anthropic', model: 'claude-sonnet', profile: null,
  branch: 'main', status: 'working', note: null, done: 0, total: 0, reported_at: ago(5), late: false,
  listening: false, ...s,
});

const card = (c: Partial<Card> & Pick<Card, 'id' | 'station_id' | 'col' | 'title'>): Card => ({
  important: false, summary: null, section: null, eta: null, ref: null, read_at: null, updated_at: ago(5), ...c,
});

const decision = (d: Partial<Decision> & Pick<Decision, 'id' | 'station_id' | 'question' | 'options'>): Decision => ({
  context: null, example: null, urgent: false, answer: null, answered_at: null, result: null, applied_at: null,
  created_at: ago(20), ...d,
});

const lease = (l: Partial<Lease> & Pick<Lease, 'id' | 'host_id' | 'station_id' | 'label' | 'status'>): Lease => ({
  sub: null, ram_mb: 4096, cpu: 4, heavy: true, reason: null, position: null, used_mb: null, peak_mb: null,
  exit_code: null, queued_at: ago(8), started_at: null, ended_at: null, elapsed_s: null, remaining_s: null,
  estimate: null, advanced_by: null, ...l,
});

// Esta prueba empieza justo cuando la persona quiere adelantarla.
const STARTS = 6;

const board: Board = {
  now: ago(0),
  tz: Intl.DateTimeFormat().resolvedOptions().timeZone,
  updated_at: ago(5),
  push_key: 'demo',
  clock: { quiet: false, mode: 'auto', quiet_from: '22:00', quiet_to: '08:00', next: nextSlot() },
  // demo-anterior ya no está en el tablero.
  settings: { project_order: ['demo-tienda', 'demo-anterior'] },
  stations: [
    station({ id: 1, host_id: 1, project: 'demo-app', section: 'backend', goal: 'Resolver todas las issues',
      done: 12, total: 30, note: 'Corriendo las pruebas de pagos', listening: true }),
    station({ id: 2, host_id: 2, project: 'demo-app', section: 'frontend', goal: 'Llegar al MVP', tool: 'codex',
      provider: 'openai', model: null, branch: 'pantalla-inicio', done: 3, total: 8, reported_at: ago(52), late: true }),
    station({ id: 3, host_id: 1, project: 'demo-tienda', section: 'catalogo', goal: 'Ordenar la documentación',
      status: 'blocked', note: 'Falta que usted elija el formato', listening: true }),
    station({ id: 4, host_id: 3, project: 'demo-tienda', section: 'pruebas', goal: 'Cubrir los pagos con pruebas',
      status: 'done', done: 10, total: 10, reported_at: ago(190) }),
    station({ id: 5, host_id: 1, project: 'demo-app', section: 'pruebas-e2e', tool: 'opencode', provider: null,
      model: null, profile: 'trabajo', done: 41, total: 45, status: 'waiting',
      goal: 'Que todas las pruebas de punta a punta pasen en Windows y en Linux sin reintentos, incluidas las de pagos y facturas',
      note: 'Esperando turno: las pruebas en marcha ya reservaron la memoria de esta PC y la mía necesita cuatro gigas' }),
    station({ id: 6, host_id: 1, project: 'demo-web', section: 'sitio', goal: 'Publicar la página de inicio', done: 7,
      total: 9 }),
    station({ id: 7, host_id: 2, project: 'demo-web', section: 'textos', tool: 'gemini', provider: 'google',
      model: null, goal: 'Revisar todos los textos', status: 'idle', done: 0, total: 0, reported_at: ago(95) }),
    station({ id: 8, host_id: 2, project: 'demo-tienda', section: 'pagos', goal: 'Conectar el cobro con tarjeta',
      done: 1, total: 6, branch: 'cobro-con-tarjeta' }),
  ],
  cards: [
    card({ id: 1, station_id: 1, col: 'doing', title: 'Corregir el cálculo de impuestos',
      summary: 'El total salía con un centavo de más.', eta: '30 min', ref: 'https://tablero.example/issues/14' }),
    card({ id: 2, station_id: 1, col: 'todo', title: 'Exportar las facturas', section: 'reportes' }),
    card({ id: 3, station_id: 1, col: 'done', important: true, title: 'La base de prueba quedó vacía',
      summary: 'Se volvió a cargar. No se perdió nada de producción.' }),
    card({ id: 4, station_id: 2, col: 'doing', title: 'Pantalla de inicio' }),
    card({ id: 5, station_id: 2, col: 'todo', title: 'Modo oscuro', read_at: ago(30) }),
    card({ id: 6, station_id: 3, col: 'todo', title: 'Guía de instalación' }),
    card({ id: 7, station_id: 4, col: 'done', title: 'Pruebas de reembolso', ref: 'PR 22' }),
    card({ id: 8, station_id: 5, col: 'doing', eta: '2 h',
      title: 'Arreglar la prueba de inicio de sesión que falla una de cada cinco veces cuando la base tarda en responder',
      summary: 'La prueba espera un tiempo fijo en vez de esperar a que aparezca el botón. Se va a cambiar en las once pruebas que hacen lo mismo y se va a medir cuántas veces fallan antes y después del cambio, para estar seguros de que era eso.' }),
    card({ id: 9, station_id: 5, col: 'done', title: 'Quitar los reintentos automáticos' }),
    card({ id: 10, station_id: 6, col: 'doing', title: 'Formulario de contacto' }),
    card({ id: 11, station_id: 6, col: 'done', title: 'Elegir las tipografías' }),
    card({ id: 12, station_id: 8, col: 'todo', important: true, title: 'Falta la clave del proveedor de cobros',
      summary: 'Cárguela en las variables del servidor. Mientras tanto sigo con datos de prueba.' }),
  ],
  decisions: [
    decision({ id: 1, station_id: 3, urgent: true, question: '¿En qué formato dejo la documentación?',
      context: 'No puedo seguir hasta saberlo.', example: 'guia/instalacion.md',
      options: [
        { label: 'Markdown en el repositorio', detail: 'Se lee en cualquier editor.', recommended: true },
        { label: 'Un sitio aparte', recommended: false },
      ] }),
    decision({ id: 2, station_id: 1, question: '¿Exporto las facturas en CSV o en PDF?',
      options: [{ label: 'CSV', recommended: true }, { label: 'PDF', recommended: false }] }),
    decision({ id: 3, station_id: 2, question: '¿Uso el menú abajo en el celular?', answer: 'Sí, abajo',
      answered_at: ago(10), options: [{ label: 'Sí, abajo', recommended: true }, { label: 'Arriba', recommended: false }] }),
    decision({ id: 4, station_id: 6, multiple: true, question: '¿Qué datos pido en el formulario de contacto?',
      options: [
        { label: 'Nombre', recommended: true },
        { label: 'Correo', detail: 'Para poder responder.', recommended: true },
        { label: 'Teléfono', recommended: false },
      ] }),
    decision({ id: 5, station_id: 8, multiple: true, question: '¿Qué formas de pago acepto?',
      answer: 'Tarjeta\nTransferencia\nY efectivo al entregar', answered_at: ago(6),
      options: [
        { label: 'Tarjeta', recommended: true },
        { label: 'Transferencia', recommended: false },
        { label: 'Pago en cuotas', recommended: false },
      ] }),
  ],
  hosts: [
    { id: 1, name: 'PC-1', os: 'linux', ram_total_mb: 16384, ram_free_mb: 8200, cpu_threads: 16, cpu_pct: 42,
      temp_c: 61, margin_mb: 3072, max_temp: 85, seen_at: ago(0),
      credentials: [{ id: 1, tool: 'claude-code', last_used_at: ago(1) }, { id: 4, tool: 'monitor', last_used_at: ago(0) }] },
    { id: 2, name: 'PC-2', os: 'linux', ram_total_mb: 16384, ram_free_mb: 9100, cpu_threads: 8, cpu_pct: 12,
      temp_c: null, margin_mb: 3072, max_temp: 85, seen_at: ago(2),
      credentials: [{ id: 2, tool: 'codex', last_used_at: ago(2) }, { id: 5, tool: 'monitor', last_used_at: ago(25) }] },
    { id: 3, name: 'PC-3', os: 'windows', ram_total_mb: 8192, ram_free_mb: 3000, cpu_threads: 4, cpu_pct: 5,
      temp_c: null, margin_mb: 3072, max_temp: 85, seen_at: ago(190),
      credentials: [{ id: 3, tool: 'claude-code', last_used_at: ago(190) }] },
    { id: 4, name: 'PC-4', os: 'linux', ram_total_mb: null, ram_free_mb: null, cpu_threads: null, cpu_pct: null,
      temp_c: null, margin_mb: 3072, max_temp: 85, seen_at: null,
      credentials: [{ id: 6, tool: 'monitor', last_used_at: null }] },
  ],
  leases: [
    lease({ id: 1, host_id: 1, station_id: 1, label: 'php artisan test', status: 'running', used_mb: 2650,
      peak_mb: 3100, started_at: ago(7), elapsed_s: 420, remaining_s: 250, estimate: 'ok' }),
    lease({ id: 2, host_id: 1, station_id: 5, sub: 'e2e-login', label: 'pnpm test:e2e', status: 'queued',
      position: 1, advanced_by: 'agent', reason: 'Falta RAM: pide 4,0 GB y hay 1,9 GB para reservar' }),
    lease({ id: 3, host_id: 1, station_id: 6, label: 'pnpm build', status: 'running', ram_mb: 2048, cpu: 2,
      heavy: false, used_mb: 900, started_at: ago(0), elapsed_s: 40, estimate: 'none' }),
    lease({ id: 4, host_id: 2, station_id: 8, label: 'cargo test', status: 'killed', ended_at: ago(40),
      reason: 'La PC se quedó sin RAM' }),
    lease({ id: 5, host_id: 1, station_id: 3, label: 'pnpm test', status: 'queued', ram_mb: 2048, cpu: 2, heavy: false,
      position: 2, reason: 'Falta RAM: pide 2,0 GB y hay 0,0 GB para reservar' }),
    lease({ id: STARTS, host_id: 1, station_id: 6, label: 'pnpm lint', status: 'queued', ram_mb: 1024, cpu: 1, heavy: false,
      position: 3, reason: 'Falta RAM: pide 1,0 GB y hay 0,0 GB para reservar' }),
    lease({ id: 7, host_id: 2, station_id: 8, label: 'cargo test --test pagos', status: 'running', ram_mb: 2048, cpu: 2,
      heavy: false, used_mb: 1500, started_at: ago(12), elapsed_s: 720, estimate: 'past' }),
    lease({ id: 8, host_id: 2, station_id: 7, label: 'pnpm check', status: 'running', ram_mb: 1024, cpu: 1,
      heavy: false, used_mb: 700, started_at: ago(75), elapsed_s: 4500, estimate: 'slow' }),
  ],
};

const task = (group: HostTask['group'], name: string, count: number, ram_mb: number, cpu_pct: number): HostTask =>
  ({ group, name, count, ram_mb, cpu_pct });

const tasks = [
  task('tests', 'php', 5, 2650, 18.4), task('tests', 'node', 3, 900, 6.1),
  task('agents', 'claude', 4, 1840, 3.2), task('agents', 'opencode', 1, 410, 0.4),
  task('apps', 'firefox', 30, 2310, 7.5), task('apps', 'node', 2, 380, 0),
  task('apps', 'servicio-de-sincronizacion-de-documentos-con-un-nombre-muy-largo', 1, 96, 0.1),
  task('system', 'systemd', 2, 24, 0), task('system', 'kworker', 41, 0, 1.3),
];

// PC-1 informa, PC-2 dejó de informar con un agente activo, PC-3 no tiene monitor y PC-4 todavía no informó.
// Para ver «Monitor apagado» en Linux, revoque en Ajustes el monitor de PC-2.
function hostDetail(id: number): HostDetail {
  const host = board.hosts.find((h) => h.id === id);
  if (!host) throw new ApiError('Esa PC no existe.', 404);
  const { credentials, margin_mb, max_temp, ...rest } = host;
  const monitor = credentials.some((c) => c.tool === 'monitor');
  const live = monitor && id === 1;
  const vary = (value: number) => Math.round(value * (0.8 + Math.random() * 0.4) * 10) / 10;
  if (live) host.cpu_pct = vary(42);
  return {
    ...rest, cpu_pct: host.cpu_pct, seen_at: live ? ago(0) : host.seen_at, monitor,
    tasks_at: live ? ago(0) : monitor && id === 2 ? ago(25) : null,
    disk_free_mb: live ? 214_000 : null, disk_busy_pct: live ? vary(3) : null,
    tasks: live ? tasks.map((t) => ({ ...t, ram_mb: Math.round(vary(t.ram_mb)), cpu_pct: vary(t.cpu_pct) })) : [],
  };
}

const advanced = [2]; // las adelantadas, en orden

function sortQueue() {
  const place = (l: Lease) => (l.advanced_by ? advanced.indexOf(l.id) : advanced.length);
  for (const host of board.hosts) {
    board.leases.filter((l) => l.host_id === host.id && l.status === 'queued')
      .sort((a, b) => place(a) - place(b) || a.id - b.id)
      .forEach((l, i) => { l.position = i + 1; });
  }
}

function moveLease(id: number, advance: boolean) {
  const l = board.leases.find((x) => x.id === id);
  if (!l) throw new ApiError('Esa prueba no existe.', 404);
  if (l.id === STARTS && l.status === 'queued') {
    Object.assign(l, { status: 'running', position: null, reason: null, started_at: ago(0), elapsed_s: 2, estimate: 'none' });
    sortQueue();
  }
  if (l.status !== 'queued') throw new ApiError('Esa prueba ya no está esperando.', 409);
  if (advance === !!l.advanced_by) return;
  l.advanced_by = advance ? 'person' : null;
  if (advance) advanced.push(id);
  else advanced.splice(advanced.indexOf(id), 1);
  sortQueue();
}

// ?demo=vacio: el tablero del primer día.
const empty = (): Board => ({
  ...board, updated_at: null, settings: { project_order: [] }, stations: [], cards: [], decisions: [], hosts: [], leases: [],
});

let loggedIn = true;

// Códigos para probar /activar: VENC-0000 venció, NOMB-0000 repite un nombre de PC y MONI-0000 es el monitor.
function loginRequest(code: string): LoginRequest {
  if (code === 'VENC-0000') throw new ApiError('El código venció. Empiece de nuevo en la terminal.', 410);
  return { host_name: 'PC-1', os: 'linux', tool: code === 'MONI-0000' ? 'monitor' : 'claude-code', profile: null, created_at: ago(1),
    pc: code === 'NOMB-0000' ? 'name_taken' : 'new' };
}

/** Imita la API en memoria: se pierde al recargar. */
export async function demoRequest(method: string, path: string, body?: unknown): Promise<unknown> {
  const input = (body ?? {}) as Record<string, any>;
  const [, resource, id, action] = path.split('/');
  const route = `${method} ${resource}`;
  const num = Number(id);

  if (route === 'GET session') return { logged_in: loggedIn };
  if (route === 'POST login') loggedIn = true;
  if (route === 'POST logout') loggedIn = false;
  if (route === 'GET board') {
    const shown = new URLSearchParams(location.search).get('demo') === 'vacio' ? empty() : board;
    return structuredClone({ ...shown, now: ago(0) });
  }
  if (route === 'GET hosts') return hostDetail(num);
  if (route === 'GET logins') return loginRequest(decodeURIComponent(id ?? ''));

  if (route === 'POST cards') {
    for (const c of board.cards) if (input.ids.includes(c.id)) c.read_at = input.read ? ago(0) : null;
  }
  if (route === 'POST decisions' && action === 'answer') {
    const d = board.decisions.find((x) => x.id === num);
    if (!d) throw new ApiError('La pregunta cambió. Léala de nuevo.', 409);
    d.answer = input.answer;
    d.answered_at = ago(0);
  }
  if (route === 'DELETE decisions') board.decisions = board.decisions.filter((d) => d.id !== num);
  if (route === 'PUT settings') {
    Object.assign(board.clock, input, { quiet: input.mode === 'away' });
  }
  if (route === 'PUT project-order') {
    board.settings = { project_order: input.projects };
    return structuredClone(board.settings);
  }
  if (route === 'PATCH hosts') Object.assign(board.hosts.find((h) => h.id === num) ?? {}, input);
  if (route === 'DELETE credentials') {
    for (const h of board.hosts) h.credentials = h.credentials.filter((c) => c.id !== num);
  }
  if (route === 'DELETE stations') {
    board.stations = board.stations.filter((s) => s.id !== num);
    board.cards = board.cards.filter((c) => c.station_id !== num);
    board.decisions = board.decisions.filter((d) => d.station_id !== num);
    board.leases = board.leases.filter((l) => l.station_id !== num);
  }
  if (route.endsWith(' leases') && action === 'next') moveLease(num, method === 'POST');
  else if (route === 'DELETE leases') {
    board.leases = board.leases.filter((l) => l.id !== num);
    sortQueue();
  }
  return undefined;
}
