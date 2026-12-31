# Diseño

## Context

Ver `proposal.md` para el motivo. Lo que condiciona la solución:

- El servidor guarda solo lo vigente. Cada reporte reemplaza las tarjetas (`cards`), una pregunta que cambia borra la anterior con su respuesta, y la nota se reescribe.
- `coord wait` corre en segundo plano y pregunta cada 5 segundos. Cuando termina, Claude Code retoma la sesión: así se entera de una respuesta. Hoy termina también si no quedan preguntas.
- `api/src/http/middleware/clean_agent_text.rs` y `clean()` en `cli/src/http.rs` dejan en un solo renglón todo texto que no esté en su lista. Sin cambiarlos, un mensaje de varios renglones llegaría pegado.
- `api/tests/tablero.rs` exige que `GET /board` no haga una consulta por puesto ni por PC. La base admite 3 conexiones (`DB_MAX_CONNECTIONS`).
- Coolify publica `api/` y `web/` juntos desde `main`, y la API solo atiende el dominio de `APP_URL`.
- `web/Caddyfile` responde 404 a toda dirección sin archivo propio, como sería `/chats/12`.

**Palabras:**

| Palabra | Qué es |
| --- | --- |
| Puesto (`station`) | Un agente en una sección de un proyecto y una PC. Su `id` es también el del chat |
| Sesión (`who.session`) | Identificador de la conversación que ocupa el puesto. No es la sesión web de la persona |
| Hecho (`event`) | Un renglón de la línea de vida |
| Topes por PC | Los límites actuales: 100 puestos, 100 preguntas y 100 tarjetas que ya no se reportan |
| `Presencia` | Lo que el servidor recuerda en memoria por unos segundos, como quién escucha. Ya existe |

## Goals / Non-Goals

**Goals:** una interfaz sin nada visual de la anterior salvo logo y colores; que un `coord` 0.3.0 siga funcionando; poder volver a la web anterior sin perder datos.

**Non-Goals:** saber si un agente está abierto o revivirlo (`revive-agents`); correr comandos (`remote-commands`); ver o manejar la sesión del agente en vivo; grabar o transcribir audio; varias cuentas; adjuntar archivos.

## Decisions

### 1. Empezar de cero en lo visual

| Se borra | Se conserva | Se modifica |
| --- | --- | --- |
| `web/src`, `DESIGN.md` | `web/public/`, `web/Dockerfile`, `web/tsconfig.json`, `brand/` | `web/Caddyfile`, `astro.config.mjs`, `package.json` y `pnpm-lock.yaml` |

- `web/Caddyfile` ya protege: `trusted_proxies`, las cabeceras de seguridad, el límite de 256 KB y su respuesta 413. Se le agregan las direcciones y no se toca lo demás. De `package.json` salen solo las dependencias que la web nueva no use.
- De `.ux/standard/tokens.json` quedan solo los colores, y de `$extensions["ux-kit.status-by-section"]`, solo sus entradas.
- `web/public/sw.js` se conserva porque mantiene vivos los avisos ya activados. Cambia solo lo que hace al tocar un aviso (decisión 6).
- La diseñan y programan sesiones de trabajo nuevas. **Pueden leer** este cambio, `revive-agents`, `remote-commands`, `openspec/specs/`, `api/`, `PRODUCT.md`, `.ux/`, `brand/` y `AGENTS.md`. **No pueden leer** el historial de git de `web/` ni de `DESIGN.md`, la web en producción ni los cambios archivados. `api/` les da la entrada, el CSRF y las rutas actuales, y no contiene nada visual.
- La tecnología sigue siendo la de `AGENTS.md`.

*Alternativas:* rediseñar sobre el código actual arrastra la disposición que se quiere eliminar. Copiar a mano toda la API en este documento crea una segunda versión que se desactualiza.

### 2. Una sola tabla de hechos

`events` guarda la línea de vida y `cards` y `decisions` siguen siendo lo vigente. Cada hecho lleva **copia** de lo que muestra, así no depende de filas que después se borran. Lo escrito no cambia nunca; lo único que se completa después, una sola vez, es `delivered_at` y `answered_at`.

| `kind` | `author` | `title` | `text` | `data` | `reply_to` |
| --- | --- | --- | --- | --- | --- |
| `message` | persona o agente | — | el mensaje | — | mensaje o tarea, opcional |
| `task` | persona | título | detalle | — | — |
| `task_declined` | agente | — | motivo | — | la tarea |
| `question` | agente | — | pregunta | `decision_id, context, example, options, urgent, multiple` | — |
| `answer` | persona | — | respuesta | `decision_id` | la pregunta |
| `applied` | agente | — | resultado | `decision_id`; `closed: true` si se cerró sin responder | la pregunta |
| `card_started`, `card_done`, `card_important` | agente | título | resumen | `section, eta, ref, important` | la tarea asignada, si la hay |
| `card_read`, `card_unread` | persona | título | — | — | el último hecho de esa tarjeta |
| `note`, `blocked` | agente | — | la nota | — | — |
| `test_killed` | sistema | nombre de la prueba | motivo | `lease_id, host` | — |

- En `author` van `person`, `agent` o `system`. `eta` es el tiempo estimado, `ref` el enlace de la tarjeta y `lease_id` la reserva de la prueba, como hoy.
- El servidor compara cada reporte con lo guardado, en la misma transacción. `card_started` sale cuando una tarjeta pasa a `doing`; `card_done`, a `done`; `card_important`, cuando pasa a ser importante sin cambiar de columna o nace importante en `todo`. `note` sale si la nota cambió y no está vacía; si a la vez el puesto pasa a `blocked`, sale solo `blocked`. Un reporte repetido no agrega nada.
- `answered_at` se anota en el mensaje o la tarea cuando el agente contesta con `reply_to`, toma la tarea o la rechaza.
- Marcar una tarjeta como leída agrega `card_read`, y deshacerlo, `card_unread`. Repetir lo mismo no agrega nada. Ninguno de los dos cambia `cards.event_id`, que sigue apuntando a lo que hizo el agente.
- **Leer el chat y leer una tarjeta son cosas aparte.** `read_event_id` dice hasta dónde se leyó el chat; `cards.read_at`, si la persona dio por vista esa tarjeta. Abrir el chat no saca nada importante de «Para usted».
- La migración anota lo vigente con su hora: cada pregunta, con su respuesta y su resultado, y cada tarjeta según su columna. Una en `todo` se anota solo si es importante. Después completa `cards.event_id`, `decisions.event_id` y `stations.last_event_id`, y pone `read_event_id` en el último hecho para no llenar de avisos el primer día. Lo que ya se había borrado no se recupera.

*Alternativa:* una tabla por tipo obliga a unir seis consultas para mostrar un chat.

### 3. Una tarea asignada es una tarjeta

Asignar crea el hecho `task` y una tarjeta en `todo` con `assigned = true`, ya leída y con la clave reservada `task-<número del hecho>`. Así aparece en el tablero sin otra lista ni otro estado.

- Mientras `assigned` sea verdadero, no la borran ni un reporte (`reemplazar`) ni el recorte de tarjetas viejas (`trim_dropped`). Un agente que use una clave con ese formato recibe 422.
- El agente la toma poniendo `task: <número>` en su tarjeta. El servidor borra la provisional y guarda ese número en `task_event_id` de la del agente. Repetirlo en los reportes siguientes no cambia nada. Da 422 si el número no es una tarea de su puesto, si ya la tomó otra tarjeta o la rechazó, o si dos tarjetas del mismo reporte lo usan.
- `coord decline` borra la provisional y anota `task_declined`.

*Alternativa:* una tabla de tareas aparte. Obliga a mostrar y contar dos listas distintas en el tablero.

### 4. Archivar en vez de borrar

- Quitar un agente pone `stations.archived_at`. Cualquier sesión puede volver a tomar ese puesto sin el 409 de «ocupado»: se limpia `archived_at` y sigue el mismo chat, con sus preguntas sin responder y sus tareas sin tomar. Las tarjetas las reemplaza su primer reporte.
- Una PC sin credenciales ni puestos activos, pero con archivados, se oculta con `hosts.hidden_at`; si no tiene ninguno, se borra como hoy. Aprobar otra vez esa PC la muestra.
- **Lo archivado no cuenta ni aparece** en `GET /board`, `/status`, los topes por PC, las preguntas visibles (`visible_decisions`) ni el resumen de los avisos (`summary`). Una credencial de agente que use un puesto archivado recibe el 404 de siempre, que pide `coord start`. Una PC oculta da 404 en `/api/ui/hosts/{id}`.

*Alternativa:* borrar el puesto y dejar los hechos sueltos. Se pierde a qué agente, proyecto y PC pertenecían.

### 5. Cómo llegan los mensajes

- `start`, `answers` y `report` responden siempre con `inbox`, aunque esté vacío. `coord` lo muestra en un bloque propio, «Mensajes de la persona», aparte de lo que escriben otros agentes. Después de imprimirlo confirma con `inbox/seen`, y recién ahí figura como «Recibido».
- `coord say [--to <número>] "<texto>"` escribe en el chat; sin texto, lo lee de la entrada estándar. `coord decline <número> "<motivo>"` rechaza una tarea. `coord` genera un `client_id` por orden y lo repite en sus reintentos.
- `coord wait` termina al haber algo en `inbox` o una respuesta nueva. Deja de terminar por falta de preguntas, salvo que la respuesta no traiga `inbox`: entonces el servidor es anterior y se comporta como hoy. A las 12 horas termina con 75 y pide dejarla otra vez.
- La skill pide contestar todo mensaje antes de seguir y dejar siempre la espera en Claude Code.
- La web y la espera siguen consultando cada pocos segundos. Con una sola persona es suficiente. Una conexión permanente (SSE o WebSocket) agregaría reconexiones y estado en el servidor sin reducir de forma apreciable la espera.
- El límite de 10 segundos deja poco margen: 5 de la consulta, más lo que tarda Claude Code en retomar. La tarea 3.3 lo mide.

*Alternativa:* escribirle a la terminal de las herramientas que no escuchan. Depende de cada programa y puede mezclarse con lo que la persona escribe ahí.

### 6. Avisos que sirven a las dos webs

Cada aviso conserva `url` como hoy (`/?tab=…`) y agrega `path` con la dirección nueva: `/chats/<id>?en=<hecho>`, o `/` si reúne varios. La web actual usa `url`; el `sw.js` nuevo usa `path` y, si falta, `url`. La web nueva abre «Para usted» con cualquier `/?tab=`. Así la API se publica antes sin romper los avisos de la web actual.

- Si la persona tiene ese chat a la vista, **no se avisa de un mensaje** de ese agente, ni ahora ni en el resumen. Pedir sus hechos la anota 15 segundos en `Presencia`. Preguntas, tarjetas importantes y pruebas cortadas avisan siempre.
- El resumen, cuando se juntan varios o al volver la persona, cuenta también los mensajes de agentes sin leer: «2 decisiones esperan su respuesta y 3 mensajes sin leer».

### 7. La web

```
 Computadora                                  Celular
 +-----------+----------------+-----------+   +-----------------+
 | Para usted| Chat del       | Tablero / |   | una parte       |
 | Chats     | agente         | PC        |   | por vez         |
 | Tablero   |                |           |   |                 |
 | PCs       | [escribir] [>] |           |   +-----------------+
 +-----------+----------------+-----------+   | cuatro lugares  |
                                              +-----------------+
```

El dibujo fija qué partes hay, **no cómo se ven**: eso lo aprueba la persona en la tarea 5.3.

- Direcciones: `/`, `/chats`, `/chats/<número>`, `/tablero`, `/pcs`, `/pcs/<número>`, `/buscar`, `/ajustes`, `/entrar` y `/activar?codigo=`. A `Caddyfile` se le agrega la regla que entrega `index.html` solo en esas, y conserva el 404 en el resto; `astro.config.mjs` hace lo mismo en desarrollo.
- `GET /board` y los hechos del chat abierto, cada 5 segundos, y al momento después de enviar algo. Con la página oculta, no consulta.
- «Para usted» ordena así: preguntas urgentes, las demás preguntas, pruebas cortadas, tarjetas importantes y mensajes de agentes sin leer, contesten o no a otro. En cada grupo, lo más viejo primero. Los mensajes llegan en `GET /board`, sin pedir cada chat.
- Se pliegan juntos tres o más `card_*` o `note` seguidos, ya leídos. Nunca un mensaje, una pregunta, una tarea o un bloqueo.
- Los borradores van en el dispositivo (`localStorage`), por chat y por pregunta. Cada envío lleva un `client_id`.
- Enter envía en la computadora; en el celular hace un renglón, porque se dicta en varias frases.
- Un chat abre en lo primero sin leer o, si no hay nada, en lo último. Desde la búsqueda o un aviso, alrededor de ese hecho, con «Volver a lo último».

### 8. Publicar sin apagar la web actual

- `api/`, `cli/`, `skill/` e instaladores se trabajan y publican desde `main`. No cambian nada visible en la web actual.
- La web nueva vive en la rama `web-nueva`, que toca solo `web/`, `DESIGN.md`, `.ux/`, `docs/`, las capturas de los README y `docker-compose.yml`. Sin esa rama, publicar el servidor desde `main` publicaría una web a medio hacer.
- La persona la prueba en su red local, con `docker-compose.yml`, datos inventados y un agente de prueba. Hoy ese archivo atiende solo en la propia PC; suma dos variables, `COORD_BIND` y `COORD_HOST`, que sin valor lo dejan igual. Con ellas la abre también desde su celular, en el mismo wifi.
- Los avisos exigen HTTPS, así que en esa prueba no funcionan: se comprueban al publicar.
- Aprobada, `web-nueva` se une a `main` y se despliega. Si algo falla, se despliega la web anterior, que sirve con el servidor nuevo.

*Alternativa:* una segunda aplicación en internet conectada a los datos reales. Permite probar con los agentes de verdad, pero agrega otra puerta de entrada al tablero y una configuración que se usa una sola vez.

## Contrato de la API

Lo que no figura aquí sigue como está en `api/`. Errores: `{ "message" }` en español. Fechas en ISO 8601 UTC.

### Agentes (`/api/v1`, credencial del agente)

| Ruta | Pide | Responde |
| --- | --- | --- |
| `POST /start`, `/answers` | igual que hoy | agrega `inbox[]` |
| `POST /report` | agrega `cards[].task?` | agrega `inbox[]` |
| `POST /inbox/seen` | `who, ids[]` (hasta 50) | 200 `{ ok }`; los ajenos o ya vistos se ignoran |
| `POST /messages` | `who, text, reply_to?, client_id` | 201 `{ id }`; repetido, 200 con el mismo `id`; 429 desde el mensaje 61 en una hora |
| `POST /tasks/{id}/decline` | `who, reason` | 200 `{ ok }`; 409 si ya fue tomada o rechazada |

`inbox[]`: `{ id, kind: message|task, title, text, reply_to, at }`. Son los `message` y `task` de la persona sin `delivered_at`, del más viejo al más nuevo, hasta 50. Los demás llegan en el pedido siguiente.

El límite de mensajes es por puesto y usa el contador en memoria que ya existe (`Intentos`), con ventana de una hora. Un repetido no cuenta; reiniciar el servidor lo pone en cero, y no importa.

`text` y `reason` se suman a los campos que conservan renglones en `clean_agent_text.rs`; `inbox[].text`, en `clean()` de `coord`, aunque la respuesta no traiga `answers`.

### Persona (`/api/ui`, cookie y CSRF)

| Ruta | Pide | Responde |
| --- | --- | --- |
| `GET /board` | — | en `stations[]`, `unread` y `last_event`; en `cards[]`, `event_id`, `assigned` y `killed` (la puso el servidor por una prueba cortada); en `decisions[]`, `event_id`; y `messages[]` |
| `POST /cards/read` | igual que hoy | igual que hoy; anota `card_read` o `card_unread` en las que cambian e ignora las de un puesto archivado |
| `GET /chats/archived` | — | solo los archivados, `{ chats: [{ id, project, section, tool, host, archived_at, last_event }] }` |
| `GET /chats/{id}/events` | uno solo de `before`, `after` o `around`; más de uno, 422; sin ninguno, lo último | `{ chat, events[], has_older, has_newer, receipts[] }` |
| `POST /chats/{id}/messages` | `kind: message\|task, title?, text?, reply_to?, client_id` | 201 con el hecho; repetido, 200; 409 si está archivado |
| `POST /chats/{id}/read` | `up_to` | 200 `{ unread }`; nunca retrocede |
| `GET /search?q=` | de 2 a 100 letras | `{ results: [{ event_id, chat_id, project, section, tool, host, archived, kind, author, excerpt, at }], more }`, hasta 50, del más nuevo al más viejo |
| `DELETE /stations/{id}` | igual que hoy | igual que hoy, pero archiva |

- `events[]`: `{ id, kind, author, title, text, data, reply_to, at, delivered_at, answered_at }`, del más viejo al más nuevo, hasta 50. `around` trae hasta 25 anteriores, ese hecho y hasta 24 posteriores.
- `receipts[]`: `{ id, delivered_at, answered_at }` de los últimos 50 envíos de la persona en ese chat. Va con `after` y sin parámetros, así la web actualiza «Enviado», «Recibido» y «Contestado» sin volver a pedir lo viejo.
- `chat`: `{ id, project, section, tool, host, archived_at, read_event_id }`.
- `last_event`: `{ id, kind, author, excerpt, at }`, con 120 letras como máximo.
- `messages[]`: `{ id, station_id, text, reply_to, at }`, los `message` de agentes posteriores a `read_event_id`, del más viejo al más nuevo, hasta 50 en total. Los demás se cuentan en `unread`.
- `unread` cuenta los hechos posteriores a `read_event_id` escritos por el agente de tipo `message`, `question`, `applied`, `card_done`, `card_important` y `blocked`, hasta 100: la web muestra «99+». Sale de una sola consulta para todos los puestos.
- Una tarea exige `title` (120 letras); un mensaje, `text`. `text` admite 4000. Preguntas y respuestas siguen en 2000.
- `reply_to`, `up_to`, `around` y `cards[].task` tienen que ser de ese mismo chat: si no, 422.
- Una respuesta sigue yendo a `POST /decisions/{id}/answer`, con una opción por renglón y el comentario debajo.
- La búsqueda usa `LIKE` sobre `title` y `text`, con `%`, `_` y `\` escapados. No distingue mayúsculas en letras sin tilde; con tilde o ñ, sí.
- `where_number`, en `api/src/http/middleware/php.rs`, suma las rutas nuevas con `{id}`.

### Base

```sql
CREATE TABLE events (
  id           INTEGER PRIMARY KEY,
  station_id   INTEGER NOT NULL REFERENCES stations(id) ON DELETE CASCADE,
  kind         VARCHAR(20) NOT NULL,
  author       VARCHAR(10) NOT NULL,
  title        VARCHAR(120),
  text         TEXT,
  data         JSON,
  reply_to     INTEGER,             -- otro hecho del mismo puesto
  client_id    VARCHAR(64),
  delivered_at TIMESTAMP,           -- solo message y task de la persona
  answered_at  TIMESTAMP,           -- los mismos
  created_at   TIMESTAMP NOT NULL,
  UNIQUE (station_id, author, client_id)
);
CREATE INDEX events_station_id_id    ON events (station_id, id);
-- Lo que cada `coord wait` pregunta cada 5 segundos.
CREATE INDEX events_inbox ON events (station_id, id)
  WHERE author = 'person' AND kind IN ('message', 'task') AND delivered_at IS NULL;
-- Lo que el tablero cuenta cada 5 segundos.
CREATE INDEX events_unread ON events (station_id, id, kind)
  WHERE author = 'agent' AND kind IN ('message', 'question', 'applied', 'card_done', 'card_important', 'blocked');
```

| Tabla | Columnas nuevas |
| --- | --- |
| `stations` | `archived_at`, `read_event_id`, `last_event_id`; aceptan vacío |
| `hosts` | `hidden_at`; acepta vacío |
| `cards` | `event_id` (último hecho) y `task_event_id`, aceptan vacío; `assigned`, falso por defecto |
| `decisions` | `event_id`; acepta vacío |

## Risks / Trade-offs

- [Un agente no contesta los mensajes] → depende de que siga la skill. El chat muestra «Recibido», no «Contestado».
- [Un agente abierto que no escucha tarda en leer] → el chat lo dice antes de enviar. Con Antigravity no hay hoy otra vía comprobada.
- [Un agente que maneje el navegador de la persona podría escribir como ella] → ya podía responder preguntas. La skill lo prohíbe, y por eso los comandos piden contraseña, en `remote-commands`.
- [Muchas consultas a la vez] → se mide con 20 agentes escuchando y dos navegadores antes de publicar (tarea 2.8).
- [El historial crece sin límite] → con 20 agentes y 200 hechos diarios de 500 letras, unos 2 MB por día; con textos largos, más. Se mide el primer mes.
- [La búsqueda se vuelve lenta] → se mide con 200 000 hechos (tarea 2.6). Un índice de texto se agrega solo si hace falta.

## Migration Plan

1. Archivar los cambios previos (tarea 1.1).
2. Al arrancar por primera vez, `start.sh` guarda una copia de la base en `/data/antes-de-los-chats`, que no se reemplaza nunca. La de siempre no alcanza: conserva solo la última, y volver atrás la reemplaza.
3. Publicar servidor y `coord` desde `main`. La web actual sigue en uso.
4. Probar la web nueva en la red local y, aprobada, unirla y desplegar.

**Volver atrás.** La web: desplegar el commit anterior. El servidor: también, porque ignora las tablas y columnas nuevas, pero **quitar un agente con el servidor anterior borra su historial**, y lo archivado vuelve a verse. Si hubiera datos dañados, se restaura la copia del paso 2 y se pierde lo posterior.
