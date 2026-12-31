# Diseño

## Context

Un «puesto» es un agente en un proyecto de una PC. El «tablero» es el servidor. «Apartar» es que la RAM y los hilos que pidió una prueba que espera no se le den a otra que está detrás. `coord run` pide una reserva al tablero, espera en la cola y late cada 5 segundos. El reparto vive en `api/src/coord/leases.rs`.

Hoy frenan la cola:
- La regla `heavy` del servidor: una sola prueba con 3 GB o más, o con la mitad de los hilos o más.
- `heavy.lock` en `cli/src/lock.rs`: repite esa regla en la PC, aunque el tablero haya dado lugar.
- `run.lock` en exclusivo cuando no hay tablero, la suma de hilos pedidos y lo que aparta quien espera, que se conservan.

Las reservas se borran al día, con sus picos. Lo que corre dentro de Docker no se mide.

## Goals / Non-Goals

**Goals:** usar la PC al máximo sin colgarla; que la persona pueda adelantar una prueba y saber cuánto falta.

**Non-Goals:** que lo aprendido cambie la reserva; frenar por disco ocupado; aprender la CPU de cada prueba; repartir pruebas entre PCs; poner un tope real de RAM o CPU a cada prueba.

## Decisions

### 1. Cuándo entra una prueba

| Recurso | Regla |
| --- | --- |
| RAM | La de hoy: el menor entre «libre menos lo reservado y sin usar» y «total menos lo reservado», menos el margen de la PC (3 GB si no se cambia) y lo que aparta quien espera antes |
| Hilos | La de hoy: los pedidos por las que corren, los que aparta quien espera antes y los suyos no pasan los de la PC |
| Temperatura | La de hoy |
| CPU al 90 % o más | Solo frena a las pesadas, como hoy |
| Arranque | Una pesada espera 10 segundos desde el `started_at` de la última pesada de esa PC, para que se vea cuánta CPU usa. Motivo: «dejando arrancar a otra prueba grande» |

«Pesada» sigue siendo 3 GB o más, o la mitad de los hilos o más. Ya no limita cuántas corren.

Un `coord` anterior no manda `command_key` y conserva `heavy.lock` en su PC. Si el servidor le diera lugar a dos pesadas suyas, la segunda apartaría RAM sin correr. Por eso, entre pedidos sin `command_key` se mantiene la regla de una sola pesada. Mientras convivan versiones, una anterior que espera puede frenar a otras; se acepta hasta que se actualice.

### 2. Recordar y avisar

Tabla `test_stats`:

| Columna | Tipo |
| --- | --- |
| `id` | Entero, clave |
| `host_id` | Entero; se borra con su PC |
| `project` | Texto |
| `command_key` | Texto de 64 |
| `peak_mb` | Entero |
| `seconds` | Entero, acepta vacío |
| `created_at` | Fecha |

Índice por `host_id`, `project`, `command_key` e `id`. Quedan las 10 últimas de cada comando, y se borra lo de más de 30 días en la limpieza que ya existe, que también debe correr cuando lo único viejo es la historia. Se guarda aparte de `leases` porque esas filas se borran al día.

`command_key` es el SHA-256, en hexadecimal, de la carpeta desde donde se corre, relativa a la raíz del *worktree* (`git rev-parse --show-toplevel`; sin git, la carpeta del puesto), con `/`, y de cada argumento en UTF-8, reemplazando lo que no lo sea, separados por un byte cero. Lo calcula `coord`, con la dependencia `sha2`. Así, `pnpm test` en dos carpetas son dos historias. Un comando con una ruta temporal no junta historia, y se acepta.

Solo se guardan las que terminan con código 0 y con alguna medida. Una cortada o fallida no representa a la prueba.

La sugerencia es el mayor pico guardado, contando la corrida que acaba de terminar, más 50 %, redondeado a medio giga hacia arriba, sin pasar lo máximo que la PC puede dar. Al terminar, `coord` escribe:
- «usó 2,0 GB de los 5,0 GB que pidió (sin contar Docker); la próxima vez puede pedir 3,0 GB», si la sugerencia es menor que lo pedido.
- «usó 6,0 GB (sin contar Docker) y había pedido 4,0 GB; la próxima vez pida 9,0 GB», si pasó lo pedido.
- «usó 2,0 GB (sin contar Docker)», en los demás casos y sin tablero. Sin medida, nada.

La skill aclara que no incluye lo que corre en Docker.

*Alternativa para después:* que el servidor reserve lo aprendido. Una medida engañosa apartaría casi nada y podría colgar la PC, así que primero se junta historia.

### 3. Adelantar

En `leases`, tres columnas que aceptan vacío: `command_key` (texto de 64), `advanced_at` (fecha) y `advanced_by` (`agent`, `person` o `returned`).

- Las adelantadas van antes que todo lo demás, por `advanced_at` y, si empatan, por `id`. No se saltan ninguna regla de lugar.
- Repetirlo no cambia nada: conserva la primera fecha y quién fue.
- Solo la persona deshace. La prueba vuelve al lugar que le toca según las reglas de la cola, y el agente ya no puede adelantarla: `advanced_by` queda en `returned`. La persona sí puede.
- El agente usa `coord next <número>`, solo con pruebas de su puesto. El número es el `id` de la reserva; lo muestran `coord status` y el mensaje de espera: «en cola, lugar 3 (número 41): …».
- El servidor no puede saber si la persona lo pidió. La skill lo exige y el tablero muestra quién adelantó.

### 4. Tiempo estimado

Cada prueba en marcha trae `elapsed_s`, `remaining_s` y `estimate`, que dice por qué hay o no hay tiempo:

| `estimate` | Cuándo | Texto |
| --- | --- | --- |
| `ok` | Lleva menos que la mediana de sus corridas | «le faltan unos 4 min» |
| `past` | Pasó la mediana | «debería terminar pronto» |
| `slow` | Superó la más larga, con tres o más | «tarda más de lo normal» |
| `none` | No hay historia, o el pedido no trae `command_key` | «sin datos todavía» |

`remaining_s` tiene valor solo con `ok`. La que espera trae su lugar en la cola. No se dice a qué hora entraría: habría que simular la cola, y la mitad de las corridas pasa su mediana.

### 5. Espacio en disco

Lo mira `coord run` antes de pedir lugar, en el disco de la carpeta donde corre. Con menos de 5 GB libres avisa y sigue. Con menos de 1 GB no corre la prueba, dice cuánto queda y termina con 75, el código de «no corrió». No espera en la cola, porque el espacio no vuelve solo. Si no puede medirlo, sigue.
- «quedan 4,0 GB libres en este disco»
- «no se corrió: quedan 0,5 GB libres en este disco. Libere espacio con una orden sin `coord run`.»

Menos de 1 GB alcanza para que un sistema deje de guardar archivos; 5 GB es lo que ocupa una compilación mediana. El monitor mide el disco de la carpeta personal, que puede ser otro.

### 6. Sin tablero

Se sigue de a una: `run.lock` en exclusivo, como hoy. `heavy.lock` deja de usarse, porque con lugar dado por el tablero ya no hay límite de pesadas.

*Alternativa para después:* una cuenta en la PC para que corran varias. Cada `coord` decidiría solo, y con poca RAM se cortarían todas a la vez.

## Contrato de la API

- `POST /api/v1/leases`: `command_key` (64 caracteres hexadecimales) y `next` (sí o no), opcionales.
- `POST /api/v1/leases/{id}/end`: la respuesta agrega `suggested_mb`, vacío si no hay historia.
- `POST /api/v1/leases/{id}/next`, con `who` (el de `add-agent-coordination`): adelanta y vuelve a repartir. Graba `agent`. Responde `{ "position": 1, "status": "queued" }`. 404 «Esa prueba no existe en esta PC.», 403 «Esa prueba es de otro agente.», 409 «Esa prueba ya no está esperando.» y 409 «La persona devolvió esa prueba a la cola.».
- `GET /api/v1/status`: sus reservas agregan `elapsed_s`, `remaining_s`, `estimate` y `advanced_by`; `id` y `position` ya están. Los tres primeros solo tienen valor en las que corren. `advanced_by` es `agent`, `person` o `null`. La historia se lee con una sola consulta.
- `POST` y `DELETE /api/ui/leases/{id}/next`: la persona adelanta (graba `person`) o deshace. 404 si no existe, 409 si ya no espera. Deshacer una no adelantada no cambia nada.
- `GET /api/ui/board`: las reservas traen los mismos campos.
- `heavy` se conserva en las respuestas.

## Risks / Trade-offs

- [Varias pruebas crecen después de arrancar] → lo reservado cuenta desde el inicio, y quedan el margen y el corte de hoy.
- [Un agente pide 1 hilo y usa todos] → la PC va lenta, y desde el 90 % no entran pesadas. Se mide en la prueba final antes de agregar otro freno.
- [Los agentes abusan de `coord next`] → se ve en el tablero y se puede deshacer mientras espera. Si ya entró, no; se acepta.
- [Sin `--label`, el tablero ve el comando acortado] → es lo de hoy, y se borra al día. En la historia queda solo la huella.

## Migration Plan

1. Copia de la base y servidor. Solo agrega una tabla y columnas: el servidor anterior funciona con la base nueva.
2. `coord` con la skill. Uno anterior sigue funcionando, sin historia.
3. Web, que entrega los instaladores.

Para volver atrás, se publica la versión anterior de esa parte. La base no se toca.
