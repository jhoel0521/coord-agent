# Design

## Context

La motivación está en `proposal.md` y el comportamiento en `specs/`. Lo que condiciona el diseño:

- El servidor no puede ver la RAM, la CPU ni los procesos de una PC: eso se mide en la PC.
- El servidor es un VPS compartido con aplicaciones en producción y construye una aplicación a la vez.
- Un agente solo trabaja mientras su sesión está abierta: el servidor no puede despertarlo.
- Los agentes obedecen lo que la persona responde, así que falsificar una respuesta equivale a darles órdenes.
- El código lo escriben siete agentes en paralelo: el contrato de abajo es lo que evita que se pisen.

### Suposiciones

| Suposición | Estado |
| --- | --- |
| Un subagente de Claude Code comparte la sesión de su maestro | **Comprobado** con un subagente real: la misma `CLAUDE_CODE_SESSION_ID` |
| `CLAUDE_PID` es el proceso de la sesión | **Comprobado**: apunta a `claude.exe` |
| La carpeta hace falta para distinguir puestos | **Comprobado**: hay una PC con dos copias del mismo repositorio, una de ellas con 30 worktrees |
| Windows no da la temperatura real sin permisos de administrador | **Comprobado**: el sensor accesible marcó 20 °C en dos lecturas con la CPU en uso, y el otro negó el acceso |
| Coolify despliega un compose con claves que genera él mismo | **Comprobado** en otra aplicación del mismo servidor |
| Al morir `coord` en Windows, muere la prueba que lanzó | Por comprobar: tarea 7.2 |
| Los avisos llegan al celular de la persona | Por comprobar con su teléfono: tarea 9.4. En iPhone hay que agregar el tablero a la pantalla de inicio |
| Al servidor le sobra memoria para dos contenedores más | Por comprobar: no tiene métricas activas. Se acota con límites de 256 MB y 64 MB |
| Codex, OpenCode y Gemini pueden usar `coord` | Sin comprobar: queda fuera de esta entrega |
| La lectura de LibreHardwareMonitor | Sin comprobar con el programa real; se prueba con datos de ejemplo |

## Goals / Non-Goals

**Goals:**

- Que ninguna protección dependa de que el agente se acuerde: vencimientos, candados y procesos atados.
- Que sumar otra herramienta sea agregar una fila de detección, sin migrar datos ni cambiar la API.

**Non-Goals:**

- Varias personas o equipos: hay una sola cuenta humana.
- Tiempo real estricto: el tablero consulta cada 5 segundos.
- Limitar la memoria de cada prueba desde el sistema operativo.

## Decisions

### 1. Tres piezas y un solo dominio

`api` (Laravel, solo JSON), `web` (Astro con React como SPA, archivos estáticos servidos por Caddy) y `coord` (Rust, en cada PC). Caddy reenvía `/api/*` a la API, así el navegador ve un solo origen: sesión en cookie `HttpOnly`, sin CORS y sin claves en el navegador. Dos dominios separados obligarían a guardar un token en el navegador.

### 2. Login con aprobación, no con claves copiadas

Es el mismo flujo que `claude login` o `gh auth login`:

```text
$ coord login https://tablero.example
  Abra   https://tablero.example/activar?codigo=WXYZ-2345
  Código WXYZ-2345
  Esperando su aprobación… listo: Claude Code quedó conectado en esta PC.
```

`coord` abre el navegador y escribe el enlace y el código antes de esperar. Un agente lo corre en segundo plano, le pasa el enlace y el código a la persona, y solo lo corre si `coord status` dice que la PC no está conectada: en primer plano no vería el código hasta que el comando termine.

La terminal pide un código, la persona lo aprueba con su sesión y la terminal, que consulta cada 3 segundos, recibe la credencial una sola vez. Se aprueba **una vez por PC y herramienta**: pedir aprobación por cada sesión dejaría a los agentes detenidos cada vez que la persona no está. Alternativa descartada: un token que se copia, porque termina en el historial y en las conversaciones de los agentes.

### 3. Cuatro niveles de identidad

| Nivel | Se define por | Lo decide | Dura |
| --- | --- | --- | --- |
| Credencial | PC y herramienta | La persona, al aprobar | Hasta que la revoque |
| **Puesto** | PC, carpeta principal del proyecto y sección | `coord start --section backend` | Mientras haya trabajo |
| Sesión | El identificador que da la herramienta | La herramienta | Lo que dura la sesión |
| Subagente | Un nombre: `coord run --sub e2e-login` | El maestro | Lo que dura la prueba |

El puesto es el dueño de las tarjetas, las decisiones y las reservas. Herramienta, proveedor, modelo, perfil y rama son datos que se muestran y se filtran.

- **Carpeta principal**: la que contiene el `git-common-dir`, así todos los worktrees de una copia comparten carpeta y dos copias no. Sin git, la carpeta actual.
- **Proyecto**: el nombre del remoto `origin`, o el de la carpeta. Se puede cambiar con `--project`.
- **Sesión viva**: el puesto incluye la PC, así que `coord` lo comprueba ahí mismo mirando si el proceso de la otra sesión sigue abierto, con su hora de inicio por si el número se reutilizó. Si se cerró, la nueva toma el puesto sin preguntar. Si el proceso es el mismo, el puesto es suyo aunque el identificador de la sesión haya cambiado. Sin ese dato, está viva si dio señales en los últimos 75 minutos.
- El servidor rechaza con 409 todo lo que mande una sesión que ya no ocupa el puesto.

### 4. El maestro reporta; los subagentes solo reservan

Un subagente termina antes de que la persona responda, no conoce el plan completo y puede haber decenas por sesión. Por eso reporta y pregunta solo el maestro, y un subagente con una duda se la devuelve en su resultado. En cambio, la RAM la pide quien corre la prueba, porque es lo que cuelga la PC. No hay nada que configurar: el subagente comparte la sesión del maestro y `coord` llega solo a su puesto.

Límite: Claude Code le da al subagente las mismas variables que al maestro, así que `coord` no puede distinguirlos. La regla vive en la skill. Si un subagente reporta por error, el siguiente reporte del maestro lo reemplaza.

### 5. Otras herramientas entran por el mismo contrato

| Herramienta | Cómo se detecta | Sesión | Proceso |
| --- | --- | --- | --- |
| Claude Code | `AI_AGENT` empieza con `claude-code`, o `CLAUDECODE=1` | `CLAUDE_CODE_SESSION_ID` | `CLAUDE_PID` |
| Codex, OpenCode, Gemini, otra | `--tool`, o el prefijo de `AI_AGENT` | Una por carpeta y sección | Sin dato |

Nada en la base ni en la API es propio de Claude. Lo que cambia por herramienta es cómo se programa su reporte de las :00 y las :30.

### 6. SQLite en un volumen, sin procesos de fondo

Un contenedor con SQLite (`WAL`, `busy_timeout` de 5 s y transacciones `IMMEDIATE`, porque en SQLite `lockForUpdate` no hace nada). Lo vencido se limpia al atender cualquier pedido. La sesión de la persona va en una cookie cifrada y la caché en archivos, así que no hay tablas para eso. Son decenas de agentes, no miles; con PostgreSQL habría otro contenedor y otra copia que cuidar.

### 7. Reservas con vencimiento

- **Latido** cada 5 s; vence a los 90 s en marcha y a los 45 s en cola. Un latido tardío la revive.
- **Pesada**, y lo decide el servidor: 3072 MB o más, o `cpu * 2 >= hilos`.
- **Cupo** = el menor de dos números, menos 3072 MB de margen y menos lo que pidieron los que esperan antes:
  - `libre medida − Σ max(0, reservado − usado)` de las que están en marcha;
  - `total − Σ reservado` de las que están en marcha.
- No empieza si la suma de CPU pasa los hilos, si la temperatura llega al límite o, siendo pesada, con la CPU al 90 % o más.
- **Candado local** del sistema operativo para las pesadas, y para todas cuando el servidor no responde.
- **Procesos atados**: en Windows, `coord` se mete en un Job Object que termina a sus hijos cuando `coord` termina; en Linux y macOS, un grupo de procesos.
- **PC sin RAM** (menos de 1024 MB en dos lecturas seguidas): el servidor elige a la que más se pasó de su reserva y solo esa se corta. Si el servidor no contesta en 2 s, se corta la que excedió la suya.

### 8. El reporte es la lista completa, no un cambio

Cada reporte manda todas las tarjetas del puesto y reemplaza las anteriores. Repetirlo no cambia nada y un agente no puede acumular basura. El avance sale de `done` y `total`, no de contar tarjetas.

### 9. Rust se compila en GitHub Actions

Compilarlo en el servidor pondría en riesgo a las otras aplicaciones. Actions publica los binarios de Windows y Linux en una versión de GitHub. El instalador descarga `coord` a `~/.coord/bin`, y `coord skill install` copia la skill que lleva adentro, así las dos tienen siempre la misma versión. La copia a `~/.claude`, a cada `~/.claude-*` y a `~/.agents` si existen, y crea `skills/` donde falte. La primera PC usa el binario compilado en ella, sin esperar a Actions.

### 10. El reloj de cada agente

El servidor no despierta a nadie. En Claude Code, la skill programa avisos de una sola vez para las próximas :00 y :30 hasta tener ocho por delante, y repone los que falten en cada reporte; es la receta que ya funciona en el tablero actual. Los avisos que se repiten llegan hasta 15 minutos tarde, y los de una vez, hasta 90 segundos antes. Por eso un reporte hasta 2 minutos antes de la hora cuenta como el de esa hora.

### 11. Despliegue detrás de otro proxy

- Coolify pone el HTTPS y enruta el dominio a `web`. Caddy escucha en `:80` sin dominio y confía en las redes privadas; si no, cambiaría `X-Forwarded-Proto` a `http` y se perdería la IP que usa el límite de intentos.
- La API confía en su proxy, y `verify_url` sale de `APP_URL`, no del pedido.
- La API corre con FrankenPHP, no con el servidor de desarrollo de Laravel.
- `APP_KEY` y las claves de los avisos se generan una vez y viven en el volumen: si cambiaran en cada despliegue, se cerrarían las sesiones y se perderían los avisos activados. El usuario de PHP debe poder escribir en el volumen.

### 12. Puntos de unión entre grupos

Los deja escritos el grupo 1, con respuestas vacías, para que nadie espere a nadie:

- **API**: `App\Coord\Stations::resolve(Request): Station` valida `who` y responde 404 o 409. `App\Coord\Notifier` tiene `decisionCreated`, `importantCard`, `testKilled` y `personIsBack`: los llaman los grupos 2 y 3 y los implementa el 3.
- **Web**: `App` monta `Decisions({ board, filter })` y `Settings({ board, open, onClose })`; la página `/activar` monta `Activate({ code })`.
- **Programa**: `identity::current() -> Result<Who>`, `http::post(ruta, json) -> Result<Value, Failure>` con `Failure::{Offline, Rejected { status, message }}`, `machine::sample() -> Machine` y `run::run(args) -> i32`.

## Contrato de la API

JSON en ambos sentidos. Fechas en ISO 8601 UTC. Errores: `{ "message": "…" }` en español, con 401, 403, 404, 409, 410, 422 o 429. `who` es `{ root, section, session }`. `host` es `{ os, ram_total_mb, ram_free_mb, cpu_threads, cpu_pct, temp_c }`, con `temp_c` en `null` si no hay sensor.

### Agentes: `Authorization: Bearer <credencial>`

| Ruta | Pide | Responde |
| --- | --- | --- |
| `POST /api/v1/login` (sin credencial) | `host_name, os, tool, profile?` | 201 `device_code, user_code, verify_url, interval, expires_in` |
| `POST /api/v1/login/token` (sin credencial) | `device_code` | 200 `token, host, tool`; 202 pendiente; 403 rechazado; 410 vencido o ya entregado |
| `POST /api/v1/start` | `who, project, provider?, model?, profile?, branch?, take` | 200 `station, next_report_at, human, answers`; 409 `message, occupant: { session, tool, seen_at }` |
| `POST /api/v1/report` | `who, status, note?, done, total, cards[], decisions[]?` | 200 `next_report_at, human, answers, unread_important` |
| `POST /api/v1/decisions` | `who, key, question, context?, example?, options[], urgent` | 201 `id, status` |
| `POST /api/v1/answers` | `who` | 200 `answers` |
| `POST /api/v1/decisions/{id}/applied` | `who, result` | 200 |
| `POST /api/v1/leases` | `who, sub?, label, ram_mb, cpu, host` | 201 `id, status, reason, position`; 422 si nunca cabría |
| `POST /api/v1/leases/{id}/beat` | `used_mb, host` | 200 `status, reason, position, kill` |
| `POST /api/v1/leases/{id}/end` | `outcome, exit_code?, peak_mb?` | 200 |
| `GET /api/v1/status` | — | 200 `now, next_report_at, human, host, leases, stations` |

- `human`: `{ available, mode }`. `answers[]`: `{ id, key, question, answer, answered_at }`.
- `stations[]` de `/status`: los de esa PC, `{ project, root, section, tool, session, seen_at }`, para saber qué secciones existen y cuál retomar.
- `status`: `working`, `waiting`, `blocked`, `idle` o `done`.
- `cards[]` (hasta 12): `{ key, col: doing|todo|done, important, title, summary?, section?, eta?, ref? }`.
- `options[]` (hasta 6): `{ label, detail?, recommended }`.
- `outcome`: `finished`, `killed` o `cancelled`.

### Persona: cookie de sesión y cabecera `X-XSRF-TOKEN`

| Ruta | Qué hace |
| --- | --- |
| `GET /api/ui/session` | `{ logged_in }` y deja la cookie `XSRF-TOKEN` |
| `POST /api/ui/login`, `POST /api/ui/logout` | Entra (`user, password`) y sale |
| `GET /api/ui/board` | Todo el tablero (abajo) |
| `POST /api/ui/cards/read` | `ids[], read` |
| `POST /api/ui/decisions/{id}/answer` | `answer`; 409 si ya se aplicó |
| `DELETE /api/ui/decisions/{id}` | Quita una ya aplicada |
| `GET /api/ui/logins/{user_code}` | `{ host_name, os, tool, profile, created_at }` |
| `POST /api/ui/logins/{user_code}` | `approve` |
| `PUT /api/ui/settings` | `mode: auto\|away\|available, quiet_from, quiet_to` |
| `PATCH /api/ui/hosts/{id}` | `margin_mb, max_temp` |
| `DELETE /api/ui/credentials/{id}`, `/stations/{id}`, `/leases/{id}` | Revoca, quita un puesto o libera una reserva |
| `POST /api/ui/push`, `DELETE /api/ui/push`, `POST /api/ui/push/test` | Activa (`endpoint, keys`), desactiva (`endpoint`) y prueba los avisos |

`GET /api/ui/board` devuelve:

```ts
{
  now, tz, updated_at, push_key,
  clock: { quiet, mode, quiet_from, quiet_to, next },
  stations: [{ id, host_id, project, root, section, tool, provider, model, profile, branch,
               status, note, done, total, reported_at, late }],
  cards: [{ id, station_id, col, important, title, summary, section, eta, ref, read_at, updated_at }],
  decisions: [{ id, station_id, question, context, example, options, urgent, answer, answered_at,
                result, applied_at, created_at }],
  hosts: [{ id, name, os, ram_total_mb, ram_free_mb, cpu_threads, cpu_pct, temp_c,
            margin_mb, max_temp, seen_at, credentials: [{ id, tool, last_used_at }] }],
  leases: [{ id, host_id, station_id, sub, label, ram_mb, cpu, heavy, status, reason, position,
             used_mb, peak_mb, exit_code, queued_at, started_at, ended_at }]
}
```

Estados de una reserva: `queued`, `running`, `finished`, `killed`, `cancelled`, `expired`, `lost`.

## Programa `coord`

| Comando | Qué hace |
| --- | --- |
| `coord login <dirección> [--tool …]` | Conecta esta PC y herramienta |
| `coord start --section <s> [--project …] [--model …]` | Toma el puesto de esta sesión |
| `coord report [archivo.json]` | Manda el reporte completo; sin archivo, lee la entrada estándar |
| `coord ask [archivo.json]` | Deja una decisión |
| `coord answers` y `coord applied <id> "Queda así: …"` | Lee las respuestas y registra qué se hizo |
| `coord run --ram 4G [--cpu 4] [--sub …] [--label …] [--wait 30m] -- <comando>` | Reserva, corre y libera |
| `coord status` | Si está conectada, hora del próximo reporte, puestos de la PC, RAM y cola |
| `coord skill install` | Copia la skill a las carpetas de los agentes |

Termina con el código del comando; con 75 si no hubo cupo dentro de `--wait`; con 137 si `coord` cortó la prueba.

Guarda `~/.coord/config.json` (dirección y credenciales por herramienta) y `~/.coord/sessions/<sesión>.json` (puesto, proceso y su hora de inicio). Acepta JSON en UTF-8, con o sin BOM, y en UTF-16, que es lo que escribe PowerShell 5.1.

## Risks / Trade-offs

- [Un agente corre una prueba sin `coord run`] → El cupo usa la RAM libre medida, así que las demás esperan. Obligarlo con hooks queda propuesto.
- [La RAM de una prueba que usa Docker está en la máquina virtual de Docker] → No figura como usada ni muere con `coord`. Cuenta en la RAM libre; se avisa en la skill.
- [El servidor cae] → `coord run` sigue con el candado local; los reportes se reintentan en el horario siguiente.
- [Alguien aprueba un código ajeno] → La pantalla muestra PC, sistema y herramienta, el código dura 10 minutos y hay límite de intentos.
- [Cambia el dominio] → Hay que repetir `coord login` en cada PC y activar de nuevo los avisos en cada dispositivo.
- [Se pierde el volumen] → Se pierden credenciales y respuestas sin aplicar; el resto vuelve con el siguiente reporte.

## Migration Plan

1. Subir la rama `release` al repositorio público.
2. Crear en Coolify un proyecto nuevo con la aplicación de tipo Docker Compose y `COORD_DOMAIN`. No se toca ningún otro proyecto del servidor.
3. Desplegar y comprobar inicio de sesión, certificado y que los datos sobreviven a un segundo despliegue.
4. Publicar los binarios, instalar `coord` y la skill en la primera PC y conectar un agente real.

**Volver atrás**: desplegar el commit anterior. Si la entrega no sirve, se borra el proyecto de Coolify y los agentes siguen con su tablero actual, que no se modifica.
