# Diseño

## Context

`coord run` corre una prueba: pide una reserva de RAM y CPU, espera en la cola de esa PC si no hay lugar, y al terminar la libera. El estado de una PC (`host`) solo se actualiza cuando un agente empieza, reporta o usa una reserva. `coord` no deja nada corriendo.

En la PC de desarrollo, con Linux, los servicios de usuario de `systemd` funcionan y corren mientras la sesión está iniciada.

Si `coord` no sabe qué herramienta lo llama, usa la única credencial guardada (`credential_in` en `cli/src/http.rs`). Con dos, responde que la PC no está conectada.

## Goals / Non-Goals

**Goals:** datos frescos sin agentes; casi nada de consumo; la menor cantidad de piezas.

**Non-Goals:** Windows y Mac, que van en otro cambio cuando se puedan probar en una PC real; cerrar programas a distancia; guardar historia o gráficos; saber qué ventana está al frente; informar sin sesión iniciada; cambiar la cola, que ya avanza con los latidos de quien espera.

## Decisions

### 1. Un servicio del usuario

`coord monitor install`:
1. Comprueba el sistema y que haya `systemd` de usuario. Si no, lo dice y no deja nada.
2. Usa la dirección del tablero ya guardada. Si no hay, indica correr `coord login <dirección>` y termina. No acepta otra: guardar una distinta borra todas las credenciales.
3. Comprueba la credencial `monitor` con el tablero, igual que `coord login`. Si falta o fue revocada, pide otra y la persona la aprueba.
4. Solo si se aprobó, escribe `~/.config/systemd/user/coord-monitor.service` y lo activa.

```
[Unit]
Description=Monitor de coord
[Service]
ExecStart=<ruta de coord> monitor run
Restart=on-failure
RestartSec=30
[Install]
WantedBy=default.target
```

`coord monitor remove` detiene el servicio, borra su archivo, avisa al tablero y borra la credencial de la PC. Sin red, limpia la PC igual y dice que falta revocarla en el tablero. `coord monitor status` dice si está activo y cuándo informó, según `~/.coord/monitor.json`, que guarda la hora del último envío y si fue rechazado; `remove` lo borra. En Windows y Mac: «El monitor todavía no está disponible en este sistema».

La credencial `monitor` no cuenta cuando `coord` busca la única guardada ni al deducir la herramienta: el servicio la pide por su nombre. Así, activarlo no cambia nada para quien ya usa `coord`. Sirve en las mismas rutas que las demás: los programas del mismo usuario ya pueden leer todas las guardadas.

*Alternativas:* `cron` no llega al ritmo de 5 segundos. Un monitor ya hecho traería otro servidor y otra pantalla para mantener.

### 2. Cinco minutos, o cinco segundos si alguien mira

Cada 5 segundos el monitor hace un pedido vacío que solo pregunta si alguien mira. Mide y manda sus datos al arrancar, cuando pasaron 5 minutos desde el último envío, cuando alguien mira, en el primer pedido después de un fallo o si el reloj volvió atrás. Reutiliza la conexión. Cuándo enviar lo decide una función que recibe las horas, para probarla sin esperar.

El servidor guarda en memoria hasta cuándo se mira cada PC: 30 segundos desde la última vez que se pidió el detalle. La web lo pide solo con la ventana abierta y visible. Si se reinicia, el tablero abierto lo vuelve a marcar.

*Alternativa:* dejar un pedido retenido 50 segundos en el servidor. Serían menos pedidos, pero habría que resolver los cortes del proxy, el cierre del servidor y cómo despertarlo. Es la misma decisión de `instant-notices`.

### 3. Qué se envía

- **PC**: lo mismo que ya mandan los agentes (`Sampler::host`), más el disco.
- **Programas**: los 20 que más RAM usan y los 20 que más CPU, sin repetir.

Los procesos se suman por grupo y nombre, y los 20 se eligen de esas líneas ya sumadas. El nombre es el del ejecutable, sin la ruta; si no se puede leer, el del proceso. Antes de sumar, `coord` lo limpia: corta en la primera `/` o `\` (`kworker/0:1` queda `kworker`), quita los caracteres de control y el final ` (deleted)`, lo limita a 120 y descarta los vacíos. El grupo es la primera regla que se cumpla:
1. **Pruebas** (`tests`): un proceso `coord` cuyo primer argumento es `run` y todo lo que cuelga de él, también si lo lanzó un agente. El propio monitor no cuenta como prueba.
2. **Agentes** (`agents`): el ejecutable o el proceso está en una lista fija: `claude`, `codex`, `opencode`, `cursor`, `gemini`. Lo que un agente lanza sin `coord run` va en Programas: contarlo como suyo metería ahí todo lo abierto desde la terminal de Cursor. Se muestra ese nombre, porque el ejecutable puede llamarse como su versión.
3. **Sistema** (`system`): corre con otro usuario, o no se puede saber con cuál.
4. **Programas** (`apps`): el resto.

El proyecto de cada prueba no se envía: el tablero ya lo muestra en su reserva.

La RAM es la proporcional si el sistema deja leerla, y si no, la residente. La CPU va de 0 a 100 sobre toda la PC (la del proceso dividida por los hilos, con tope de 100) y sale de dos lecturas separadas por un segundo.

**Disco**, el de la carpeta personal: espacio libre, y qué parte del tiempo estuvo trabajando entre las dos lecturas, según `/proc/diskstats`. Si el sistema de archivos no permite saberlo, va vacío. Los dos campos se mandan siempre, y `null` borra el dato anterior. No se usa `/proc/pressure/io`, que mide esperas de los programas y no cuánto trabaja el disco.

### 4. Activo, sin señales o apagado

`tasks_at` es la hora de todo lo que manda el monitor. La web calcula:
- **Monitor apagado**: no hay credencial `monitor`.
- **Monitor activo**: `tasks_at` tiene menos de 10 minutos.
- **Monitor sin señales**: el resto. Si nunca informó: «Monitor activado, todavía sin datos».

Se ven en la ventana de detalle. El aviso actual de la tarjeta, a los 75 minutos, queda como está. La lista y el disco vencen juntos a los 10 minutos.

Una PC sin monitor conserva los 75 minutos de hoy. El detalle trae su propia hora, porque los agentes renuevan la de la PC. Si el monitor era lo único conectado de una PC, al quitarlo la PC sale del tablero, como hoy con la última credencial.

### 5. Fallos

- **Credencial rechazada (401) o ausente**: el servicio termina bien, para que `systemd` no lo reinicie, y `status` dice cómo activarlo. En la próxima sesión arranca, es rechazado y termina otra vez, hasta que se active de nuevo.
- **Cualquier otro fallo**: espera 30 segundos y reintenta.
- **PC suspendida**: el próximo envío se compara con el reloj de la PC, así que al despertar informa en la primera vuelta.

## Contrato de la API

`POST /api/v1/monitor`, con credencial `monitor`; con otra, 403. La PC sale de la credencial. Sin `host` ni `tasks`, solo pregunta. Con los dos, guarda. Con uno solo, 422. Responde `{ "live": true|false }`.

| Campo | Tipo y límite |
| --- | --- |
| `host` | Como en `start` (`HostSample`), más los dos de disco |
| `host.disk_free_mb` | Entero, 0 a 100 000 000, opcional |
| `host.disk_busy_pct` | Decimal, 0 a 100, opcional |
| `tasks` | Lista, 0 a 40 |
| `tasks[].name` | Texto, 1 a 120, sin `/` ni `\` |
| `tasks[].group` | `tests`, `agents`, `system` o `apps` |
| `tasks[].count` | Entero, 1 a 100 000 |
| `tasks[].ram_mb` | Entero, 0 a 100 000 000 |
| `tasks[].cpu_pct` | Decimal, 0 a 100 |

- `POST /api/v1/monitor/remove`: borra la credencial `monitor` y las cuatro columnas de esa PC. Con otra credencial, 403. Revocarla desde el tablero también las borra. Responde `{ "removed": true }`.
- `GET /api/ui/hosts/{id}`: marca que alguien mira. 404 si la PC no existe. Con más de 10 minutos, `tasks` va vacía y el disco en `null`, pero `tasks_at` se conserva para decir desde cuándo.

```json
{ "id": 1, "name": "PC-1", "os": "linux", "ram_total_mb": 32000, "ram_free_mb": 12000,
  "cpu_threads": 16, "cpu_pct": 12.5, "temp_c": 51.0, "seen_at": "2026-01-01T14:05:00Z",
  "monitor": true, "tasks_at": "2026-01-01T14:05:00Z", "disk_free_mb": 500000, "disk_busy_pct": 3.0,
  "tasks": [{ "name": "node", "group": "tests", "count": 5, "ram_mb": 900, "cpu_pct": 12.0 }] }
```

El tablero general no cambia: el disco se ve solo en el detalle.

En `hosts` hay cuatro columnas nuevas que aceptan vacío: `tasks` (JSON), `tasks_at`, `disk_free_mb` y `disk_busy_pct`. Los demás pedidos no las tocan.

## Risks / Trade-offs

- [El servicio gasta] → límites sobre toda la PC, medidos 10 minutos en cada ritmo: menos de 15 MB de RAM, 0,1 % de CPU en el normal y 1 % en el rápido. Si no se cumplen, no se publica. Lo primero que se recorta es leer la RAM proporcional solo en los programas que van a la lista.
- [Un pedido cada 5 segundos por PC] → es vacío y casi nunca escribe: la credencial anota su uso una vez por minuto.
- [El nombre de un programa puede decir algo privado] → se ve solo con la sesión de la persona. Un agente que maneje su navegador también podría verlo, como el resto del tablero.
- [Se actualiza `coord` con el servicio corriendo] → `install.sh` reinicia el monitor al final si estaba activo.

## Migration Plan

Servidor, `coord` y después la web, que entrega los instaladores. Las columnas solo se agregan: el servidor anterior funciona con la base nueva. Para volver atrás, `coord monitor remove` y la versión anterior.
