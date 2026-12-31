# Diseño

## Context

Ver `proposal.md` para el motivo. Las palabras *puesto*, *sesión* y *hecho* se usan como en el diseño de `rebuild-as-agent-chat`. Un **pedido** (`order`) es algo que la persona le pide a una PC.

- El monitor (`coord monitor`) corre como servicio de usuario de systemd y le pregunta algo al servidor cada 5 segundos; tras un fallo de red espera 30. Un pedido vacío (`{}`) no escribe en la base, y así debe seguir.
- `cli/src/config.rs::Session` guarda, por sesión, el puesto, la herramienta, el proceso y su hora de inicio. El proceso solo se conoce en Claude Code (`CLAUDE_PID`). Del perfil (`CLAUDE_CONFIG_DIR`) se conserva solo el nombre, no la ruta.
- `coord` guarda como carpeta la principal del repositorio, aunque el agente trabaje en una copia aparte (`git worktree`).
- El servidor no tiene procesos de fondo: lo vencido se limpia al atender un pedido.
- Las terminales modernas entregan el programa a otro proceso y terminan enseguida, así que quien las abre no sabe qué número de proceso quedó ni si falló.
- Comprobado el 2026-12-31 en la PC de desarrollo: Claude Code 2.1.358 acepta `--resume <id>` y `--remote-control`; Antigravity (`agy`) 1.6.7 acepta `--conversation <id>`, `--remote-control` y `--prompt-interactive`; existen `systemd-run` y `xdg-terminal-exec`, y los servicios de usuario ven la pantalla. **Abrir un agente así no se ensayó.**

`--remote-control` permite seguir esa sesión desde la aplicación de la propia herramienta.

## Goals / Non-Goals

**Goals:** saber siempre si un pedido se cumplió, falló o no se sabe; no abrir nunca dos veces la misma conversación.

**Non-Goals:** Windows y Mac; una PC sin sesión gráfica; cerrar agentes desde la web; ver la terminal; comandos.

## Decisions

### 1. El ensayo decide

El grupo 1 de las tareas se hace antes que todo lo demás y termina con una respuesta por herramienta: se puede o no se puede. Si Claude Code no pasa, el cambio se detiene y se rediseña. Si Antigravity no pasa, sale de la tabla de la decisión 4 y sus agentes dicen que no se pueden revivir.

### 2. Lo que `coord` guarda al tomar el puesto

`Session` suma, todos opcionales para leer los archivos viejos:

| Campo | Qué es |
| --- | --- |
| `conversation` | Identificador con el que la herramienta retoma. En Claude Code es la misma sesión; en Antigravity lo define el ensayo |
| `folder` | Carpeta exacta donde está el agente |
| `config_dir` | Ruta completa de `CLAUDE_CONFIG_DIR`, si la hay |

`coord start` y la adopción de una sesión reiniciada mandan al servidor `folder` y si se puede revivir. `conversation` y `config_dir` no salen de la PC. La carpeta sí, porque la persona necesita saber dónde se abre; la carpeta principal ya se manda hoy.

En las herramientas que no dicen su proceso, `coord` busca hacia arriba el primer antecesor que sea esa herramienta, por nombre de ejecutable o por el primer argumento si corre dentro de `node` o `bun`.

### 3. Abierto, cerrado o sin datos

- El monitor revisa en cada vuelta los procesos guardados, comparando también su hora de inicio para no confundirlos con otro que reuse el número. Manda `sessions` solo cuando algo cambió y en cada envío completo.
- El servidor guarda `session_open` y `session_at` cuando cambian. La última señal del monitor vive en `Presencia`, en memoria, así una consulta vacía no escribe.
- `session_state` se calcula al leer, con el primer motivo que corresponda:

| Estado | `session_reason` | Cuándo |
| --- | --- | --- |
| `unknown` | `no_monitor` | La PC no tiene el monitor activado |
| `unknown` | `no_signal` | Pasaron 30 segundos sin su señal |
| `unknown` | `old_coord` | Ese monitor no informa sesiones |
| `unknown` | `no_process` | No se conoce el proceso de ese agente |
| `open`, `closed` | — | Según el último aviso |

Si está escuchando sigue siendo un dato aparte: un agente puede estar abierto sin escuchar.

### 4. Revivir

```
 Web                 Servidor                 PC (monitor)
 Revivir  ------->   waiting
                     taken            <----   pregunta cada 5 s
                                              ¿ya está abierto? -> failed
                     running          <----   abre la terminal
 "Abierto" <------   done             <----   ve vivo el proceso
```

El servidor manda solo el número de sesión. **El comando se arma en la PC**, con una tabla fija y lo guardado en la decisión 2:

| Herramienta | Comando |
| --- | --- |
| Claude Code | `claude --remote-control --resume <conversación> "<texto>"` |
| Antigravity | `agy --remote-control --conversation <conversación> --prompt-interactive "<texto>"` |

`<texto>` es siempre «Lea sus mensajes con la skill coord-agent y siga».

**Cómo se sabe qué proceso quedó.** El monitor lanza, con `systemd-run --user`, `xdg-terminal-exec coord monitor open <pedido>`. Ese subcomando interno corre ya dentro de la terminal: toma un candado por sesión, entra en la carpeta, pone `CLAUDE_CONFIG_DIR`, anota su propio número de proceso y **se reemplaza por la herramienta** (`exec`). En Linux el reemplazo conserva el número y la hora de inicio, así que el monitor sabe qué vigilar sin intermediarios. Si no puede reemplazarse, anota el motivo.

| Qué ve el monitor | Resultado |
| --- | --- |
| El proceso sigue vivo 5 segundos después de abrir | `done` |
| Nadie anotó un proceso en 25 segundos | `failed`: no se pudo abrir la terminal |
| Hay un motivo anotado | `failed`: ese motivo |
| El proceso terminó antes de 5 segundos | `failed`: la herramienta se cerró al abrir; quizá esa conversación ya no existe |
| Falta la carpeta, la conversación o la pantalla | `failed`: se dice cuál, sin abrir nada |

- Se usa la conversación exacta y no `--continue`, que abre la última de la carpeta.
- El programa se busca con la terminal de la persona (`bash -lc 'command -v claude'`), porque el servicio no tiene su `PATH`.
- El identificador acepta solo letras, números, guion y guion bajo, y viaja como argumento, nunca dentro de un texto de shell.
- `systemd-run` separa la terminal del servicio: reiniciar el monitor no la cierra.

*Alternativas:* `claude --bg` no necesita terminal, pero existe en una sola herramienta y la persona no vería al agente en su PC. `tmux` no está instalado. Un programa intermediario que lea la terminal captura el error exacto, pero queda entre la persona y su herramienta mientras dure.

### 5. Un pedido se entrega una sola vez

`waiting → taken → running → done | failed`. También termina en `expired`, si nadie lo recogió en 2 minutos, o en `unknown`, si se recogió y pasaron 2 minutos sin noticias. Pasa a `taken` en la misma transacción que lo entrega. De `unknown` puede salir si la PC vuelve y cuenta qué pasó. No se reintenta solo.

Los vencimientos no pueden depender de que alguien consulte: con la PC apagada y el celular bloqueado no llega ningún pedido. La API arranca **una tarea propia** que cada 15 segundos vence los pedidos y manda su aviso. Lo demás sigue sin procesos de fondo.

`orders` nace aquí con lo que necesita revivir; `remote-commands` le agrega lo suyo.

## Contrato de la API

| Ruta | Pide | Responde |
| --- | --- | --- |
| `POST /api/v1/start` | agrega `folder?`, `revivable?`, `revive_reason?` | igual |
| `POST /api/v1/monitor` | agrega `can?: ["revive"]` y `sessions?: [{ session_id, open }]` | agrega `orders[]` |
| `POST /api/v1/monitor/orders/{id}` | `state: running\|done\|failed, error?` | 200 `{ ok }`; 404 si es de otra PC; 409 si ya terminó |
| `GET /api/ui/board` | — | en `stations[]`, `folder, session_state, session_reason, session_at, revivable, revive_reason` |
| `POST /api/ui/chats/{id}/revive` | `client_id` | 201 con el hecho; repetido, 200; 409 con el motivo si ya está abierto, no se puede o hay otro pedido en curso |

- `orders[]`: `{ id, type: revive, session_id }`. Solo con la credencial del monitor de esa PC.
- `session_id` es `who.session`. Uno que no es de esa PC se ignora.
- `can` y `sessions` van en los envíos completos y cuando cambian; no necesitan `host` ni `tasks`.
- `GET /chats/{id}/events` agrega `order: { id, type, state, error, ended_at }` a los hechos `revive`, y `orders[]` con los que terminaron en los últimos 10 minutos o siguen en curso, para actualizarlos sin volver a pedir lo viejo.
- Nuevo `kind` en `events`: `revive`, de la persona. No cuenta como sin leer.
- `error` conserva sus renglones en `clean_agent_text.rs`; las rutas con `{id}` se suman a `where_number`.

```sql
CREATE TABLE orders (
  id         INTEGER PRIMARY KEY,
  host_id    INTEGER NOT NULL REFERENCES hosts(id)    ON DELETE CASCADE,
  station_id INTEGER NOT NULL REFERENCES stations(id) ON DELETE CASCADE,
  event_id   INTEGER NOT NULL REFERENCES events(id)   ON DELETE CASCADE,
  type       VARCHAR(10) NOT NULL,
  state      VARCHAR(10) NOT NULL DEFAULT 'waiting',
  client_id  VARCHAR(64) NOT NULL,
  error      TEXT,
  created_at TIMESTAMP NOT NULL,
  news_at    TIMESTAMP NOT NULL,   -- última noticia de la PC
  ended_at   TIMESTAMP,
  UNIQUE (station_id, client_id)
);
CREATE INDEX orders_host_state ON orders (host_id, state);
```

Columnas nuevas que aceptan vacío: en `stations`, `folder`, `session_open`, `session_at`, `revivable` y `revive_reason`; en `hosts`, `can`.

## Risks / Trade-offs

- [Revivir no se ensayó] → decisión 1.
- [El agente revivido se detiene a pedir un permiso en su terminal] → se contesta desde la aplicación de esa herramienta, por el control remoto. La web lo dice al revivir.
- [Dos agentes de Antigravity en la misma carpeta] → si no se sabe cuál es cuál, no se ofrece revivir.
- [Una actualización de la herramienta cambia sus opciones] → el pedido falla y se dice; no se intenta otra forma.
- [La persona cerró la sesión de su PC] → el monitor se detiene con ella y el chat dice «Sin datos».

## Migration Plan

Publicar servidor, después `coord` y por último la web. **Volver atrás:** desplegar lo anterior; la tabla y las columnas nuevas no molestan. Un monitor nuevo con un servidor anterior no recibe pedidos.
