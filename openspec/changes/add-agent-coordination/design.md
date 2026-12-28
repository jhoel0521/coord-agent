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
| Los avisos llegan al celular de la persona | Por comprobar con su teléfono: tarea 9.6. En iPhone hay que agregar el tablero a la pantalla de inicio |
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

`api` (Laravel para Rust, solo JSON), `web` (Astro con React como SPA, archivos estáticos servidos por Caddy) y `coord` (Rust, en cada PC). Caddy reenvía `/api/*` a la API, así el navegador ve un solo origen: sesión en cookie `HttpOnly`, sin CORS y sin claves en el navegador. Dos dominios separados obligarían a guardar un token en el navegador. Caddy manda `Content-Security-Policy: frame-ancestors 'none'`.

`web` usa `typescript` ^6, porque `@astrojs/check` 0.9 no admite la 7, y su imagen se construye con Node 22.23.4 o posterior, que es lo que pide Astro.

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

- **Qué PC es**: `coord` genera una sola vez un `machine_id` aleatorio y lo manda en el login. El servidor reconoce la PC por él, nunca por el nombre, que cualquiera puede declarar. Aprobar otra vez la misma PC y herramienta reemplaza la credencial anterior.
- **Entrega**: `device_code` y token son aleatorios de 32 bytes. El token se genera al entregarlo y en la base queda solo su hash. `coord` solo acepta `https://`, salvo en `localhost`, y guarda sus archivos legibles solo por su usuario.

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
- **Sesión viva**: lo decide `coord`, porque solo la PC ve los procesos. Pide el puesto con `take: false`; si lo ocupa otra sesión, el servidor responde siempre 409 con `occupant`, sin juzgar si sigue viva. `coord` busca esa sesión en `~/.coord/sessions/`: si su proceso ya cerró (compara también la hora de inicio, por si el número se reutilizó) o es el mismo que el suyo, repite con `take: true` y el servidor le da el puesto. Sin datos del proceso, lo toma solo si `seen_at` tiene más de 75 minutos. En otro caso, termina con error.
- **Sesión reiniciada**: si no hay archivo para la sesión actual, `coord` busca uno con el mismo proceso, hora de inicio y carpeta principal, lo adopta y repite `start` con `take: true` antes de seguir.
- El servidor rechaza con 409 todo pedido con `who` de una sesión que ya no ocupa el puesto. `beat` y `end` no llevan `who`: la RAM de una prueba en marcha se cuenta aunque el puesto haya cambiado de sesión.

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

Un contenedor con SQLite (`WAL`, `busy_timeout` de 5 s y transacciones `IMMEDIATE`, porque en SQLite `lockForUpdate` no hace nada). Lo vencido se limpia al atender cualquier pedido. La sesión de la persona va en una cookie cifrada y la caché en archivos, así que no hay tablas para eso. Todos van en la configuración de `src/config/`. Las transacciones de SQLite de `laravel-rust` ya empiezan con bloqueo de escritura, que equivale a `IMMEDIATE`. Son decenas de agentes, no miles; con PostgreSQL habría otro contenedor y otra copia que cuidar.

### 7. Reservas con vencimiento

- **Latido** cada 5 s; vence a los 90 s en marcha y a los 45 s en cola. Un latido tardío la revive en el estado que tenía, aunque ya corra otra pesada: esa prueba está en marcha y no se corta, pero nadie nuevo empieza hasta que haya cupo.
- **Pesada**, y lo decide el servidor: 3072 MB o más, o `cpu * 2 >= hilos`. `coord` calcula lo mismo para su candado.
- **Cupo** = el menor de dos números, menos 3072 MB de margen y menos lo que pidieron los que esperan antes:
  - `libre medida − Σ max(0, reservado − usado)` de las que están en marcha;
  - `total − Σ reservado` de las que están en marcha.
- No empieza si la suma de CPU pasa los hilos, si la temperatura llega al límite o, siendo pesada, con la CPU al 90 % o más.
- **Candado local** del sistema operativo: primero el cupo del servidor y después el candado, con latidos mientras lo espera; nadie espera cupo con el candado tomado. Toda prueba toma uno compartido y la pesada, además, uno exclusivo de pesadas. Sin servidor, la prueba toma el primero en exclusivo, así espera a todas las que ya corren, y empieza cuando la RAM libre alcanza para lo pedido más 3072 MB.
- **Sin servidor** es un fallo de red, el tiempo agotado, un 5xx o una respuesta que no es el JSON de la API, como durante un despliegue. En cola, `coord` pasa a ese modo tras tres latidos fallidos. Sin credencial válida o sin puesto, `coord run` trabaja igual, avisa y muestra el comando que falta.
- **Procesos atados**: en Windows, `coord` se mete en un Job Object con «matar al cerrar» y conserva el identificador hasta terminar (`into_handle()`), porque soltarlo antes lo mata sin devolver el código. Todo lo que lanza queda adentro. Para cortar, termina la prueba y sus descendientes, los mismos que suma `used_mb`, avisa al servidor (2 s como máximo) y sale con 137: al cerrarse el Job mueren los procesos que queden. En Linux, la prueba va en su propio grupo y `coord` lo termina ante SIGINT, SIGTERM y SIGHUP (opción `termination` de `ctrlc`); ante SIGKILL no puede, y es un límite conocido.
- **Medidas**: `ram_free_mb` es la memoria disponible (`available_memory()`), no la libre, que en Linux descuenta la caché. `used_mb` suma `coord run` y sus descendientes, sin hilos (`without_tasks()`). La temperatura se descarta fuera de 25 a 115 °C, o si no cambia en 5 lecturas mientras la CPU varía 30 puntos.
- **Liberada por la persona**: `beat` responde `cancelled` con `kill: false`. Una prueba en marcha sigue, y `coord` avisa y deja de latir; una en cola termina con 75.
- **Prueba cortada**: al recibir `killed`, el servidor crea en su puesto una tarjeta importante (`kill-<id>`, en `done`) con lo reservado y lo usado, y la avisa solo con `testKilled`.
- **PC sin RAM** (menos de 1024 MB en dos latidos seguidos de la misma reserva, que cuenta el servidor): el servidor elige a la que más se pasó de su reserva y solo esa se corta. Si ninguna se pasó, corta la que más RAM usa. Si el servidor no contesta en 2 s, `coord` corta la suya si excedió lo reservado; si no, espera 10 s y la corta si la PC sigue igual.

### 8. El reporte es la lista completa, no un cambio

Cada reporte manda todas las tarjetas del puesto y reemplaza las anteriores. Repetirlo no cambia nada y un agente no puede acumular basura. Cada puesto tiene un objetivo (`goal`), y `done` de `total` es cuánto lleva hacia él; no sale de contar tarjetas. El objetivo se pone al empezar: `start` responde 422 si el puesto no tiene uno y el pedido no lo trae. Un `goal` nuevo, en `start` o en un reporte, reemplaza al anterior. Las preguntas son la excepción: `decisions[]` solo agrega o actualiza por `key`, y omitir una no la borra.

### 9. Rust se compila en GitHub Actions

Compilarlo en el servidor pondría en riesgo a las otras aplicaciones. Actions publica los binarios de Windows y Linux en una versión de GitHub. El instalador descarga `coord` a `~/.coord/bin`, y `coord skill install` copia la skill que lleva adentro, así las dos tienen siempre la misma versión. La copia a `~/.claude`, a cada `~/.claude-*` y a `~/.agents` si existen, y crea `skills/` donde falte. La primera PC usa el binario compilado en ella, sin esperar a Actions.

### 10. El reloj de cada agente

El servidor no despierta a nadie. En Claude Code, la skill deja con `CronCreate` una sola tarea de una vez, la de `next_report_at`, que `coord` muestra en la hora local de la PC: a los 30 minutos si `human.available`, a la hora si no. Cada reporte, y cada inicio o vuelta de sesión, borra las que sobren y pone la siguiente. Antes eran ocho por delante; la persona las quitó porque le llenaban la lista. Si un reporte falla, la cadena se corta hasta que la persona escriba. Las tareas que se repiten llegan hasta 30 minutos tarde, y las de una vez, hasta 90 segundos antes. Por eso un reporte hasta 2 minutos antes de la hora cuenta como el de esa hora: al responder `/report`, la API calcula `next_report_at` y `human` con la hora actual más 2 minutos. El tablero, `start` y `status` usan la hora actual.

### 11. Despliegue detrás de otro proxy

- Coolify pone el HTTPS y enruta el dominio a `web`. Caddy escucha en `:80` sin dominio y confía en las redes privadas; si no, cambiaría `X-Forwarded-Proto` a `http` y se perdería la IP que usa el límite de intentos.
- La API confía solo en proxies de redes privadas, nunca en cualquiera, y toma como IP del cliente la primera pública contando desde la derecha. `verify_url` sale de `APP_URL`, no del pedido.
- Límites por minuto: 5 contraseñas fallidas por IP, 10 `POST /login` por IP y 30 `POST /login/token` por `device_code`.
- La API corre como el binario de release que publica GitHub Actions, no con `cargo run -- serve`.
- El volumen es `/data` y la base, `DB_DATABASE=/data/database.sqlite`. El arranque crea, solo si faltan, `/data/app_key`, que exporta como `APP_KEY`, y `/data/vapid.json` (`{ publicKey, privateKey }`), que la API lee de `COORD_VAPID_PATH`; el `subject` es `APP_URL`. Si esas claves cambiaran en cada despliegue, se cerrarían las sesiones y se perderían los avisos activados. El usuario con el que corre la API debe poder escribir en el volumen.
- El compose pasa a la API `APP_URL=https://${COORD_DOMAIN}`, `APP_ENV=production`, `APP_DEBUG=false`, `COORD_TZ` (zona horaria de la persona), `COORD_ADMIN_USER` y `COORD_ADMIN_PASSWORD=${SERVICE_PASSWORD_ADMIN}`, que genera Coolify. Es la única cuenta. La contraseña no tiene valor por defecto en el repositorio y, si llega vacía, nadie entra.

### 12. Puntos de unión entre grupos

Los deja escritos el grupo 1, con respuestas vacías, para que nadie espere a nadie. También deja completos el esquema, los modelos, las rutas, la configuración y las dependencias: después solo los cambia quien coordina, a pedido.

- **API, del grupo 2**: `coord::stations::resolve(&Credential, &Who) -> laravel::Result<Station>` valida `who` y responde 404 o 409. También son suyos `/status` y quitar un puesto o una credencial.
- **API, del grupo 3**, en `coord`: `settings::reloj()` da el `Clock`, con `next(now)`, `quiet(at)` y `late(reported_at, status, now)`; `settings::all()` y `settings::put(clave, valor)`; `leases::sweep()`, que corre como middleware en cada pedido, y `leases::release_station(&station)`; `notifier` con `decision_created(&decision)`, `important_card(&card)`, `test_killed(&lease)` y `person_is_back()`. El grupo 2 llama a `person_is_back()` en cada reporte con la persona disponible y al guardar ajustes; sin un resumen pendiente, no hace nada. El reporte de las 08:00 dispara el resumen aunque llegue hasta 2 minutos antes, así que `person_is_back()` no vuelve a mirar la hora. `notifier` envía después de confirmar la transacción y de responder, con 5 s como máximo.
- **Web**: `App` monta `Decisions({ board, filter })` y `Settings({ board, open, onClose })`; la página `/activar` monta `Activate({ code })`, con `Login` delante si no hay sesión. Un aviso push es `{ title, body, url, tag }`, con `url` `/?tab=decisiones` o `/?tab=tablero`, que `App` lee.
- **Programa**: `identity::current() -> Result<Who>`, `http::post(ruta, json) -> Result<Value, Failure>` con `Failure::{Offline, Rejected { status, message }}`, `machine::sample() -> Machine` y `run::run(args) -> i32`.

### 13. Marca

Símbolo de cinco flechas en formación, con la primera en el color de acento. Tinta `#0B0F19`, acento `#00D2FF`, secundario `#6366F1`, fondo claro `#F4F7FB` y fondo oscuro `#080C16`; tipografías Geist y Geist Mono. El cian no se lee sobre fondo claro: ahí el acento es una versión oscura que llega a 4,5:1.

Las reglas de uso están en `DESIGN.md` y los archivos, en `brand/` y `web/public/icons/`. `web/src/tokens.css` es un bloque `@theme` de Tailwind 4 con `light-dark()`. El código usa solo estos nombres: `--color-bg`, `--color-surface`, `--color-raised`, `--color-line`, `--color-ink`, `--color-muted`, `--color-accent`, `--color-on-accent`, `--color-ok`, `--color-warn`, `--color-danger`, `--color-info`, `--font-sans`, `--font-mono`, `--radius-sm`, `--radius-md` y `--radius-lg`.

### 14. El tablero se agrupa por proyecto

Cada proyecto es una sección aparte, en orden alfabético para que no salte de lugar: nombre, contadores, barra de avance, una fila por agente con su objetivo y su barra, y sus tres columnas. Nunca hay tarjetas de dos proyectos en una columna. La clave es `project`, así el mismo proyecto en dos PCs es una sola sección. Cada sección se puede plegar y el navegador lo recuerda. Arriba de todo queda solo lo que necesita a la persona, también separado por proyecto.

### 15. La API usa Laravel para Rust

Se usa `laravel-rust` 0.5.0 con Rust 1.99 o más, en vez de PHP. Motivos:

- `coord` ya está en Rust: un solo lenguaje en el proyecto.
- El servidor no necesita PHP ni Composer.

Las fechas de la base conservan el formato de PHP (`2026-12-23 18:00:00`, en UTC, sin zona). SQLite compara fechas como texto, y las filas viejas tienen ese formato.

Las migraciones llevan los mismos nombres de archivo que en PHP. Sobre una base hecha por PHP, `migrate` no corre nada.

El binario se compila en GitHub Actions y se descarga con un SHA-256 fijo, porque el servidor de producción es compartido y no compila.

## Contrato de la API

JSON en ambos sentidos. Fechas en ISO 8601 UTC. Errores: `{ "message": "…" }` en español, con 401, 403, 404, 409, 410, 419, 422 o 429. `who` es `{ root, section, session }`. `host` es `{ os, ram_total_mb, ram_free_mb, cpu_threads, cpu_pct, temp_c }`, con `temp_c` en `null` si no hay sensor.

`/api/v1/*` va en `src/routes/api.rs`, sin sesión ni CSRF; `/api/ui/*` lleva el grupo `web`, con cookies, sesión y CSRF. Las pruebas de Laravel marcan sus pedidos como del mismo origen, así que el control CSRF se comprueba aparte, en la tarea 9.1.

### Agentes: `Authorization: Bearer <credencial>`

| Ruta | Pide | Responde |
| --- | --- | --- |
| `POST /api/v1/login` (sin credencial) | `machine_id, host_name, os, tool, profile?` | 201 `device_code, user_code, verify_url, interval, expires_in` |
| `POST /api/v1/login/token` (sin credencial) | `device_code` | 200 `token, host, tool`; 202 pendiente; 403 rechazado; 410 vencido o ya entregado |
| `POST /api/v1/start` | `who, project, goal?, provider?, model?, profile?, branch?, take, host` | 200 `station, next_report_at, human, answers`; 409 `message, occupant: { session, tool, seen_at }`; 422 si falta el objetivo |
| `POST /api/v1/report` | `who, status, goal?, note?, done, total, cards[], decisions[]?, host` | 200 `next_report_at, human, answers, unread_important` |
| `POST /api/v1/decisions` | `who, key, question, context?, example?, options[], urgent` | 201 `id, status` |
| `POST /api/v1/answers` | `who` | 200 `answers` |
| `POST /api/v1/decisions/{id}/applied` | `who, result, answered_at` | 200; 409 si la respuesta cambió y hay que leerla de nuevo |
| `POST /api/v1/leases` | `who, sub?, label, ram_mb, cpu, host` | 201 `id, status, reason, position`; 422 si nunca cabría |
| `POST /api/v1/leases/{id}/beat` | `used_mb, host` | 200 `status, reason, position, kill` |
| `POST /api/v1/leases/{id}/end` | `outcome, exit_code?, peak_mb?` | 200 |
| `GET /api/v1/status` | — | 200 `now, next_report_at, human, host, leases, stations` |

- `human`: `{ available, mode }`. `answers[]`: `{ id, key, question, answer, answered_at }`.
- `stations[]` de `/status`: los de esa PC y los de sus mismos proyectos en otras PCs, `{ project, host, here, root, section, goal, doing, tool, seen_at }`. `here` dice si es de esta PC y `doing` son los títulos de sus tarjetas en marcha. Así un agente sabe qué sección retomar y qué tarea ya tiene otro. Para apartar una tarea, manda un reporte con su tarjeta en `doing` antes de empezar; un reporte vale a cualquier hora.
- `unread_important` es cuántas importantes del puesto siguen sin leer. El `status` de una decisión es `pending`, `answered` o `applied`.
- `status`: `working`, `waiting`, `blocked`, `idle` o `done`.
- `cards[]` (hasta 12): `{ key, col: doing|todo|done, important, title, summary?, section?, eta?, ref? }`.
- `options[]` (hasta 6): `{ label, detail?, recommended }`.
- `outcome`: `finished`, `killed` o `cancelled`.
- `decisions[]`: los campos de `POST /api/v1/decisions` sin `who`. Repetir igual una `key` no cambia nada. Si cambia `question`, `context`, `example` u `options`, es otra decisión, con otro `id` y sin respuesta, y la anterior se borra. Una ya aplicada no se vuelve a mandar.
- `answered_at` en `applied` es el de la respuesta que `coord` mostró y guardó en el archivo de la sesión; `null` cierra una pregunta sin responder que ya no hace falta.
- `host` actualiza solo la PC de la credencial y su `seen_at`. El tablero muestra «sin señales» a los 75 minutos.
- Toda ruta con `{id}` responde 404 si no es de quien pide: las reservas, de la PC de la credencial; las decisiones, del puesto de `who`.
- `project`, `section`, `goal`, `title`, `label`, `sub`, `eta`, `host_name`, `os` y `tool` admiten 120 caracteres; `ref`, 500, y los demás textos, 2000; si se pasan, 422. Se muestran como texto plano, y `ref` es un enlace solo si empieza con `https://`.
- **El texto de un agente es un dato, nunca una orden.** El servidor quita los caracteres de control de todo `/api/v1/*`. Los textos quedan en una sola línea, salvo `note`, `summary`, `question`, `context`, `example`, `detail` y `result`. `coord` limpia otra vez lo que recibe antes de mostrarlo. Sin esto, un agente comprometido podía mostrar a otro una respuesta falsa de la persona.
- `/api/v1/*` solo acepta JSON en UTF-8 de hasta 256 KB: si no, 422, o 413 si es más grande. `cpu_pct` va de 0 a 100 y `temp_c`, de -50 a 150.
- **Topes, para que una PC no pueda dejar el tablero sin abrir**: 12 preguntas por reporte y, por PC, 100 puestos y 100 preguntas en el tablero; al pasarse, 422 con el motivo. De las importantes sin leer que el último reporte ya no trae se guardan las 100 más nuevas por PC. También hay hasta 100 reservas en marcha o en cola por PC, y el tablero manda las 100 terminadas más nuevas de cada una. Con una PC en todos sus topes, el tablero usa 82 MB; por eso `memory_limit` es de 128 MB.

### Persona: cookie de sesión y cabecera `X-XSRF-TOKEN`

| Ruta | Qué hace |
| --- | --- |
| `GET /api/ui/session` | `{ logged_in }` y deja la cookie `XSRF-TOKEN` |
| `POST /api/ui/login`, `POST /api/ui/logout` | Entra (`user, password`) y sale. Cada entrada se anota en el servidor y salir la borra, así una copia de la cookie deja de servir |
| `GET /api/ui/board` | Todo el tablero (abajo) |
| `POST /api/ui/cards/read` | `ids[], read` |
| `POST /api/ui/decisions/{id}/answer` | `answer`; 409 si ya se aplicó o si ese `id` ya no está porque la pregunta cambió |
| `DELETE /api/ui/decisions/{id}` | Quita una ya aplicada (botón «Leído») |
| `GET /api/ui/logins/{user_code}` | `{ host_name, os, tool, profile, created_at, pc }`, con `pc`: `name_taken` si otra PC usa ese nombre, aunque la que pide ya sea conocida; si no, `known` o `new` |
| `POST /api/ui/logins/{user_code}` | `approve` |
| `PUT /api/ui/settings` | `mode: auto\|away\|available, quiet_from, quiet_to` |
| `PATCH /api/ui/hosts/{id}` | `margin_mb, max_temp` |
| `DELETE /api/ui/credentials/{id}`, `/stations/{id}`, `/leases/{id}` | Revoca, quita un puesto o libera una reserva. Una PC sin credenciales ni puestos sale del tablero |
| `POST /api/ui/push`, `DELETE /api/ui/push`, `POST /api/ui/push/test` | Activa (`endpoint, keys`), desactiva y prueba (`endpoint`) los avisos de un dispositivo. Solo acepta los servicios de avisos de los navegadores |

`GET /api/ui/board` devuelve:

```ts
{
  now, tz, updated_at, push_key,
  clock: { quiet, mode, quiet_from, quiet_to, next },
  stations: [{ id, host_id, project, root, section, tool, provider, model, profile, branch,
               goal, status, note, done, total, reported_at, late }],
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
| `coord start --section <s> --goal "…" [--project …] [--model …]` | Toma el puesto de esta sesión con su objetivo. Sin `--goal`, conserva el que ya tenía |
| `coord report [archivo.json]` | Manda el reporte completo; sin archivo, lee la entrada estándar |
| `coord ask [archivo.json]` | Deja una decisión |
| `coord answers` y `coord applied <id> "Queda así: …"` | Lee las respuestas y registra qué se hizo |
| `coord run --ram 4G [--cpu 4] [--sub …] [--label …] [--wait 30m] -- <comando>` | Reserva, corre y libera |
| `coord status` | Si está conectada, hora del próximo reporte, puestos de la PC, RAM y cola |
| `coord skill install` | Copia la skill a las carpetas de los agentes |

Sin `--cpu`, `coord run` pide 1 hilo; sin `--wait`, espera 30 minutos. Escribe al instante, y cada vez que cambia, su lugar en la cola y el motivo. Un agente lo corre siempre en segundo plano, porque su herramienta corta a los pocos minutos lo que corre en primer plano. En Windows busca el comando en `PATH` con las extensiones de `PATHEXT`, porque `pnpm` es `pnpm.cmd`.

Termina con el código del comando; con 75 si no hubo cupo dentro de `--wait`; con 137 si `coord` cortó la prueba.

Guarda `~/.coord/config.json` (dirección, `machine_id` y credenciales por herramienta) y `~/.coord/sessions/<sesión>.json` (puesto, proceso, su hora de inicio y las respuestas mostradas). Acepta JSON en UTF-8, con o sin BOM, y en UTF-16, que es lo que escribe PowerShell 5.1.

## Risks / Trade-offs

- [Un agente corre una prueba sin `coord run`] → El cupo usa la RAM libre medida, así que las demás esperan. Obligarlo con hooks queda propuesto.
- [La RAM de una prueba que usa Docker está en la máquina virtual de Docker] → No figura como usada ni muere con `coord`. Cuenta en la RAM libre; se avisa en la skill.
- [El servidor cae] → `coord run` sigue con el candado local; los reportes se reintentan en el horario siguiente.
- [Alguien aprueba un código ajeno] → La pantalla muestra PC, sistema y herramienta, y avisa si la PC es nueva o si otra ya usa ese nombre; el código dura 10 minutos y hay límite de intentos.
- [Los agentes de un mismo usuario del sistema comparten `~/.coord`, y el servidor no distingue a uno que maneja el navegador de la persona] → Los puestos evitan errores, no a un agente malicioso. La skill le prohíbe abrir el tablero, aprobar códigos y usar la sesión de otro puesto, y el límite va en el README.
- [Cambia el dominio] → Hay que repetir `coord login` en cada PC y activar de nuevo los avisos en cada dispositivo.
- [Se pierde el volumen] → Se pierden credenciales y respuestas sin aplicar; el resto vuelve con el siguiente reporte.

## Migration Plan

1. Subir la rama `release` al repositorio público.
2. Crear en Coolify un proyecto nuevo con la aplicación de tipo Docker Compose, el dominio en el servicio `web` (puerto 80) y las variables de la decisión 11. No se toca ningún otro proyecto del servidor.
3. Desplegar y comprobar inicio de sesión, certificado y que los datos sobreviven a un segundo despliegue.
4. Publicar los binarios, instalar `coord` y la skill en la primera PC y conectar un agente real.

**Volver atrás**: desplegar el commit anterior. Si la entrega no sirve, se borra el proyecto de Coolify y los agentes siguen con su tablero actual, que no se modifica.
