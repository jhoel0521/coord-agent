# Diseño

## Context

Ver `proposal.md` para el motivo. Usa los pedidos (`orders`), su vencimiento, la carpeta del agente (`folder`) y el estado del monitor de `revive-agents`.

- El servidor no distingue a la persona de un agente que maneje su navegador. Hasta ahora el daño posible era un mensaje falso; con comandos sería una PC entera.
- El monitor corre en un solo hilo: espera hasta 10 segundos una respuesta y 30 tras un fallo. Así no puede mandar la salida de un comando cada pocos segundos.
- La API acepta 256 KB por pedido, y `clean_agent_text.rs` limpia los textos que recibe.

## Goals / Non-Goals

**Goals:** que apagarlo funcione siempre; que un comando no quede corriendo sin que nadie lo sepa; que nada de lo que escribe un agente se ejecute.

**Non-Goals:** una terminal interactiva; administrador (`sudo` con contraseña); Windows y Mac; varias PCs a la vez; programar comandos; detectar claves en la salida.

## Decisions

### 1. Se protege quién lo manda, no qué manda

1. **Apagado por defecto.** `coord monitor commands on` lo activa en esa PC. Exige una terminal interactiva y escribir una confirmación. La web no puede activarlo.
2. **Contraseña otra vez.** El permiso dura 15 minutos **fijos** desde que se escribe, solo en ese dispositivo, con un botón para cerrarlo antes. No se alarga con el uso: si no, un agente en el navegador podría mantenerlo abierto. Se guarda en `person_sessions.unlocked_until` y sus fallos cuentan junto a los de la entrada (`login-failed:<ip>`).
3. **Ruta solo de la persona**, en `/api/ui`.
4. **Todo pedido creado queda en el chat**, también el vencido. Sin permiso no se crea ninguno.

*Alternativas:*
- *Lista de comandos permitidos.* `git`, `bash`, `npm` o cualquier intérprete permitido ejecuta lo que sea, así que la lista daría una seguridad falsa y frenaría justo los casos que motivan el cambio.
- *Huella o llave del dispositivo (WebAuthn).* Protege mejor la contraseña, pero no de un servidor tomado, y suma recuperación y alta de dispositivos. Queda para después.
- *SSH o una red privada.* Ya existe y no depende de Coord, pero exige configurar cada equipo y escribir comandos en una terminal desde el celular.

### 2. Apagar es un estado, no un pedido

Un pedido vence a los 2 minutos; apagar no puede vencer. Por eso no usa `orders`:

- `commands on` crea un identificador al azar en `~/.coord/commands.json`. El monitor lo manda en cada consulta mientras exista, y el servidor lo guarda en `hosts.commands_id` solo si cambió.
- Apagar desde la web copia ese identificador en `hosts.commands_off_id`. **Desde ese momento el servidor no acepta comandos para esa PC**, esté conectada o no: cancela los que esperan y detiene los que corren en cuanto la PC informe.
- Mientras el monitor siga mandando ese identificador, la respuesta trae `commands_off: true`. Al recibirla, borra el archivo y deja de mandarlo.
- Activarlo otra vez en la terminal crea uno distinto, y vuelve a funcionar.

### 3. Dónde y cómo corre

- El servidor manda el comando y la sesión. **La carpeta la pone la PC**, de lo que guardó al tomar el puesto. Es donde trabaja el agente, también si es una copia aparte (`git worktree`). Si ya no existe, falla y lo dice.
- El comando se escribe en `~/.coord/commands/<pedido>/`, legible solo por el usuario. El monitor lanza `systemd-run --user --unit=coord-cmd-<pedido>` con el subcomando interno `coord monitor exec <pedido>`, que lo lee de ahí. Así el comando no pasa por los argumentos de systemd, que interpreta `%` y `$`.
- `exec` corre `bash -lc <comando>` en esa carpeta, sin entrada. Junta salida y errores, y guarda solo los primeros 16 KB y los últimos 48: el disco no se llena. Al terminar escribe el código.
- La unidad usa `KillMode=control-group` y `RuntimeMaxSec` con el límite: detener o vencer cierra todo lo que abrió.
- El límite es de 10 minutos y se puede elegir hasta 2 horas. Hasta 3 a la vez por PC; el cuarto da 409.

### 4. El monitor con comandos en marcha

- Un segundo hilo atiende los comandos: cada 2 segundos informa los que corren, con la salida completa si cambió y sin ella si no. El hilo principal sigue como hoy. Mientras corre un comando, la web pide los hechos de ese chat cada 2 segundos y no cada 5: así la salida se ve con menos de 5 de atraso.
- La respuesta a ese informe trae `stop`. Por eso detener no necesita otro pedido.
- Al arrancar, el monitor mira las carpetas que quedaron y sigue cada comando por el nombre de su unidad:

| Qué encuentra | Qué informa |
| --- | --- |
| La unidad sigue activa | `running`, y sigue |
| Terminó y hay código | `done`, con el código |
| Terminó sin código, y pasó el límite | `failed`: se cortó por tiempo |
| Terminó sin código, y se pidió detener | `stopped` |
| Terminó sin código por otra causa | `failed`: se cortó, por ejemplo al apagar la PC |

- La carpeta del pedido se borra cuando el servidor confirma el final. Las que queden se borran a los 7 días.
- `coord` quita los códigos de color y de control antes de mandar la salida: el servidor solo quita el primer carácter de cada uno y dejaría restos.

### 5. El agente se entera, si la persona quiere

La casilla «Avisarle al agente» viene marcada: el caso normal es un agente frenado que espera ese resultado. Al terminar, el `inbox` del agente trae el comando, el resultado y las últimas 4000 letras de la salida. La sección recuerda que la salida puede traer claves.

Borrar una salida la quita de la base y del `inbox` si el agente no la leyó. Lo que ya leyó no se puede retirar, y la web lo dice.

## Contrato de la API

| Ruta | Pide | Responde |
| --- | --- | --- |
| `POST /api/v1/monitor` | agrega `commands?`: el identificador, o `null` si está apagado | agrega `commands_off` |
| `POST /api/v1/monitor/orders/{id}` | `state` admite `stopped`; agrega `exit_code?, output?, cut_bytes?` | agrega `stop` |
| `POST /api/ui/unlock` | `password` | 200 `{ until }`; 401; 429 |
| `POST /api/ui/lock` | — | 200 `{ ok }` |
| `GET /api/ui/session` | — | agrega `unlocked_until` |
| `POST /api/ui/chats/{id}/commands` | `command` (2000), `timeout_s` (de 10 a 7200), `notify_agent`, `client_id` | 201 con el hecho; repetido, 200; 423 sin permiso; 409 con el motivo |
| `GET /api/ui/chats/{id}/commands` | — | `{ commands: [{ text, at }] }`, los últimos 20 distintos |
| `POST /api/ui/orders/{id}/stop` | — | 200; 409 si ya terminó |
| `DELETE /api/ui/orders/{id}/output` | — | 200; 409 si todavía corre |
| `POST /api/ui/hosts/{id}/commands-off` | — | 200; sirve aunque la PC esté desconectada |

- `orders[]` agrega `{ type: command, command, timeout_s }`. `output` reemplaza a la anterior, no se suma; sin el campo, no cambia.
- `order`, en los hechos de la web, agrega `output, cut_bytes, exit_code, started_at, output_deleted_at, notify_agent`.
- `hosts[]` del tablero y `GET /hosts/{id}` agregan `commands: on|off|turning_off|unavailable`. `turning_off` es apagado en el servidor y sin confirmar por la PC.
- `inbox[]` agrega `kind: command`, con `{ command, state, exit_code, output }`.
- Nuevo `kind` en `events`: `command`, de la persona, con el comando en `text`. No cuenta como sin leer.
- `command` y `output` conservan sus renglones en `clean_agent_text.rs` y en `clean()` de `coord`. Las rutas con `{id}` se suman a `where_number`.
- Un comando que corre y no da noticias en 2 minutos pasa a `unknown`, como todo pedido. Detener necesita la sesión de la persona, pero no la contraseña.

| Tabla | Columnas nuevas; aceptan vacío salvo indicación |
| --- | --- |
| `orders` | `command`, `timeout_s`, `exit_code`, `output`, `cut_bytes`, `started_at`, `stop_at`, `output_deleted_at`; `notify_agent`, verdadero por defecto |
| `hosts` | `commands_id`, `commands_off_id` |
| `person_sessions` | `unlocked_until` |

## Risks / Trade-offs

- [Alguien obtiene la contraseña o toma el servidor: controla las PCs con comandos activados] → riesgo aceptado por la persona. Lo reducen el apagado por defecto, el permiso corto y el historial. Los README lo dicen al explicar cómo activarlo.
- [Un agente en el navegador aprovecha los 15 minutos] → posible mientras el permiso está abierto. Lo reducen el tiempo fijo, el botón para cerrarlo y la prohibición en la skill; no lo impiden.
- [Un programa con el mismo usuario puede activar los comandos] → ya puede correr lo que quiera en esa PC.
- [La salida trae una clave] → queda en la base hasta que la persona la borre, y en las copias de la base que ya existan.
- [La persona cierra la sesión de su PC] → systemd corta los comandos, y el chat dice que se cortaron o que no se sabe.
- [Un servidor tomado ignora el apagado] → `coord monitor commands off` en la PC no depende del servidor.

## Migration Plan

Publicar servidor, después `coord` y por último la web. Nada cambia hasta que la persona active los comandos en una PC. **Volver atrás:** `coord monitor commands off` en cada PC y desplegar lo anterior; las columnas nuevas no molestan.
