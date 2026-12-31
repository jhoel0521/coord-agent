# Propuesta

## Why

La persona dirige agentes de varias herramientas y PCs, desde la oficina y desde el celular. Hoy solo puede contestar lo que ellos preguntan: no puede escribirles, y lo que marca como listo desaparece.

La web actual está pensada como un tablero para mirar. Adaptarla conservaría esa forma de trabajo, así que se borra y se hace de cero.

## What Changes

Es la primera de tres entregas:

| Entrega | Cambio | Qué suma |
| --- | --- | --- |
| 1 | `rebuild-as-agent-chat` (este) | Web nueva, chat e historial |
| 2 | `revive-agents` | Saber si un agente está abierto y revivirlo |
| 3 | `remote-commands` | Correr comandos en una PC desde el chat |

- **BREAKING. Se borra toda la interfaz web y se crea otra desde cero.** Se conservan el logo, los colores, los instaladores, los avisos ya activados y la dirección con la que se aprueba una PC. Quien la programe no parte del código ni del diseño anterior.
- **Un chat por agente**, agrupados por proyecto, sin importar la herramienta o la PC. La persona escribe, pregunta o da una tarea cuando quiere, y el agente contesta ahí.
- **Línea de vida**: el chat guarda mensajes, preguntas, respuestas y tareas, con su hora y sin fecha de borrado. Nada desaparece al marcarlo como listo.
- **Responder con comentario**: la opción se elige, se comenta si se quiere y después se envía.
- **El celular hace todo lo que hace la computadora**, con el menú abajo.
- El tablero de tareas y el monitor de PCs siguen, con pantallas nuevas.
- El dibujo del chat reserva el lugar de lo que suman las entregas 2 y 3. Su detalle se dibuja y se aprueba en cada una.

## Capabilities

### New Capabilities

- `agent-chat`: mensajes y tareas entre la persona y cada agente, y su historial.
- `web-app`: qué lugares tiene la web, cómo se llega a ellos y qué deben cumplir en celular y computadora.

### Modified Capabilities

- `board`: lo leído y lo que un reporte ya no trae sale de lo pendiente, pero queda en el historial. La vista única, la cabecera y el bloque destacado se reemplazan por `web-app`.
- `decisions`: elegir una opción ya no la envía, y una pregunta aplicada queda en el historial.
- `agent-notices`: un agente escucha también los mensajes, tenga o no preguntas pendientes.
- `notifications`: avisa cuando un agente le contesta a la persona, y el aviso abre ese chat.

## Impact

- **Web**: se borran `web/src` y `DESIGN.md`, y se rehacen. `web/Caddyfile` y la configuración del proyecto se modifican sin perder sus protecciones. `web/public/install.sh` e `install.ps1` no cambian de lugar, porque de ahí se instala `coord`.
- **API y base**: una tabla nueva de historial, columnas nuevas y rutas nuevas. A las respuestas actuales solo se les agregan campos, así que un `coord` 0.3.0 sigue funcionando, sin chat.
- **Programa**: leer y escribir mensajes, y escuchar sin preguntas pendientes.
- **Skill, README, `AGENTS.md`, `PRODUCT.md` y capturas**.
- **Requisito previo**: cambia requisitos de `add-agent-coordination`, `queue-priority-and-multiple-choice`, `instant-notices` y `pc-monitor`, que siguen sin archivar. Se archivan antes de empezar.
- La web en producción sigue igual hasta que la persona pruebe la nueva en su red local, desde la computadora y el celular, y la apruebe.
- **Límite conocido**: solo un agente de Claude Code que escucha en segundo plano se entera de un mensaje en 10 segundos o menos. Uno de otra herramienta, como Antigravity (`agy`), lo lee en su próximo reporte, y el chat lo dice.
