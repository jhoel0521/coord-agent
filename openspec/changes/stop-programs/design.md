# Diseño

## Context

Ver `proposal.md` para el motivo. Un **pedido** (`order`) es algo que la persona le pide a una PC.

- El monitor corre como servicio de usuario de systemd. Cada 5 segundos le pregunta al servidor si alguien mira la PC y cada 5 minutos manda todo; si alguien mira, todo va cada 5 segundos. Una consulta vacía (`{}`) no escribe en la base, y así debe seguir.
- `cli/src/tasks.rs` ya lee todos los procesos y los suma por programa. Descarta el detalle.
- El servidor guarda en `hosts.tasks` la última lista. No hay ningún camino del servidor a la PC.
- `revive-agents`, sin programar, planeó una tabla `orders` donde el puesto y el hecho son obligatorios. Detener no pertenece a un chat.
- Medido el 2026-12-31 en la PC de desarrollo: `docker stats --no-stream` tarda 2 segundos.

## Goals / Non-Goals

**Goals:** que un pedido nunca detenga otra cosa que la que la persona vio; que ver procesos y contenedores no haga más pesado el monitor cuando nadie mira.

**Non-Goals:** Windows y Mac; correr comandos (`remote-commands`); borrar contenedores, imágenes o datos; cambiar prioridades; historial de uso.

## Decisions

### 1. Dos cosas viajan a la PC: qué y cuál, nunca un comando

El servidor manda `action` y `target`; el programa decide cómo hacerlo. Aunque alguien tome el servidor, solo puede detener lo que la PC acepta detener.

| `action` | Proceso | Contenedor |
| --- | --- | --- |
| `stop` | `SIGTERM`; espera 10 s | `docker stop <id>`, que ya fuerza a los 10 s |
| `force` | `SIGKILL` | — |
| `start` | — | `docker start <id>` |

*Alternativa:* usar los comandos de `remote-commands`. Descartada: obligaría a activar el permiso de correr cualquier cosa para poder cerrar un programa.

### 2. Un proceso es su número y su hora de inicio

`target` de un proceso lleva `pid` y `started`. La PC abre primero un descriptor del proceso (`pidfd_open`), después compara la hora de inicio y recién entonces manda la señal por ese descriptor. Así un número reusado entre la comparación y la señal tampoco recibe nada. Un contenedor se nombra con su identificador completo, que no se reusa.

### 3. Qué se puede detener lo decide la PC

`stoppable` va en cada proceso y se comprueba otra vez al cumplir. Es falso si:

- es de otro usuario;
- es el monitor, o un antecesor suyo;
- pertenece a la sesión del escritorio: su unidad de systemd es `session.slice` o `init.scope` del usuario.

Al detener una prueba, la señal va a `coord run`, que ya corta a sus hijos y libera la reserva. Para un agente, la web cruza el proceso con los puestos y nombra cuál es.

### 4. Los contenedores salen del programa `docker`

`docker ps` y `docker stats --no-stream`, con salida JSON y 5 segundos de límite entre los dos, en su propio hilo para no frenar las medidas. Respeta el contexto y los permisos de la persona. El proyecto sale de la etiqueta de Compose; las demás etiquetas, los comandos y los montajes se descartan en la PC.

Solo se piden cuando alguien mira y en el envío de cada 5 minutos.

*Alternativa:* hablar con el socket de Docker. Evita lanzar un programa, pero hay que resolver a mano contextos, Docker sin administrador y Podman.

### 5. Los procesos viajan solo si alguien mira

El detalle va en el envío de cada 5 segundos, hasta 20 por programa y 200 en total, y vive en `Presencia`, en memoria. En la base queda solo la suma por programa, como hoy. Los contenedores siguen la misma regla.

### 6. El pedido

`waiting → taken → done | failed`, o `expired` si nadie lo recogió en 1 minuto. Pasa a `taken` en la misma transacción que lo entrega, así que se entrega una sola vez. Tras 1 minuto en `taken` sin noticias se muestra como `unknown`. Los dos vencimientos se calculan al leer: nadie necesita un aviso, porque la persona está mirando.

El monitor lo recoge en su consulta de cada 5 segundos, sin otra conexión.

### 7. Se activa en la PC

`coord monitor stop on` escribe un archivo en la carpeta de `coord` y pide una terminal interactiva; `off` lo borra. El monitor lo lee al informar (`can`) y al cumplir. El monitor se aprobó con la promesa de que no cerraba nada, así que una actualización no puede cambiarlo sola.

La web no pide la contraseña cada vez: lo peor que se logra es cerrar programas, y se confirma.

## Contrato de la API

| Ruta | Pide | Responde |
| --- | --- | --- |
| `POST /api/v1/monitor` | agrega `can?: ["stop"]`, `processes?`, `containers?`, `docker?` | agrega `orders[]` |
| `POST /api/v1/monitor/orders/{id}` | `state: done\|failed, error?` | 200 `{ ok }`; 404 si es de otra PC; 409 si ya terminó |
| `GET /api/ui/hosts/{id}` | — | agrega `can_stop`, `processes[]`, `containers[]`, `docker` y `orders[]` |
| `POST /api/ui/hosts/{id}/orders` | `action, target, client_id` | 201 con el pedido; repetido, 200; 409 si no está activado o la PC no da señales; 422 si no está en lo último que informó la PC o no se puede detener |

- `processes[]`: `{ program, group, pid, started, folder?, ram_mb, cpu_pct, stoppable }`; `program` y `group` son los de `tasks[]`.
- `containers[]`: `{ id, name, image, project?, state, started_at, ram_mb, cpu_pct }`, hasta 100. Incluye los detenidos desde la web en las últimas 24 horas, con `state: exited`.
- `docker`: `ok`, `missing`, `down`, `denied` o `slow`.
- `target`: `{ kind: process, pid, started }` o `{ kind: container, id }`.
- `orders[]` en la web: `{ id, action, target, name, state, error, created_at }`, los de la última hora. En el monitor: `{ id, action, target }`.
- `error` de un proceso que no se cerró: `still_running`. La web ofrece «Forzar».
- Una ruta nueva con `{id}` se suma a `where_number`.

```sql
CREATE TABLE orders (
  id         INTEGER PRIMARY KEY,
  host_id    INTEGER NOT NULL REFERENCES hosts(id) ON DELETE CASCADE,
  action     VARCHAR(10) NOT NULL,
  target     TEXT NOT NULL,          -- JSON
  name       VARCHAR(120) NOT NULL,  -- lo que vio la persona
  state      VARCHAR(10) NOT NULL DEFAULT 'waiting',
  error      TEXT,
  client_id  VARCHAR(64) NOT NULL,
  created_at TIMESTAMP NOT NULL,
  taken_at   TIMESTAMP,
  ended_at   TIMESTAMP,
  UNIQUE (host_id, client_id)
);
CREATE INDEX orders_waiting ON orders (host_id, id) WHERE state = 'waiting';
```

En `hosts`, `can`, que acepta vacío.

## Risks / Trade-offs

- [Alguien entra a la cuenta de la persona y le cierra programas] → viene apagado, no corre comandos y queda anotado en `orders`.
- [Detener una base de datos en medio de una escritura] → se pide el cierre normal primero; la confirmación de un contenedor dice qué proyecto deja de andar.
- [Un contenedor con reinicio automático] → `docker stop` lo respeta y no vuelve solo hasta reiniciar Docker.
- [Un programa que se vuelve a abrir solo] → la web muestra «Detenido» y el nuevo proceso aparece en la lista.
- [El nombre de la carpeta revela un proyecto] → ya lo revela el puesto del agente; solo se manda de procesos de la persona.

## Migration Plan

Publicar servidor, después `coord` y por último la web. La persona corre `coord monitor stop on` en cada PC donde lo quiera. **Volver atrás:** desplegar lo anterior; la tabla y la columna no molestan.
