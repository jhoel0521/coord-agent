# Diseño

## Context

La persona responde en el tablero y la respuesta queda guardada hasta que el agente la aplica con `coord applied`. Hasta entonces, cada reporte y cada `coord answers` la muestran otra vez. `coord` anota en el archivo de la sesión qué respuestas mostró y con qué fecha (`answers`).

Una pregunta (`coord ask`) avisa en el momento, salvo en la ventana de silencio o en modo viaje, que van al resumen.

Claude Code retoma la sesión cuando termina un comando que dejó en segundo plano. Eso es lo que se aprovecha, y hay que comprobarlo primero.

Lo que la persona hace sobre una prueba, como liberarla, ya le llega a `coord run` en su latido.

## Goals / Non-Goals

**Goals:** que una respuesta haga seguir a un agente detenido en Claude Code, sin gastar turnos mientras espera.

**Non-Goals:** las demás herramientas; conversar desde el tablero; abrir puertos en la PC; despertar una sesión cerrada; usar los eventos MCP de Claude Code mientras sean una beta.

## Decisions

### 1. `coord wait`

Consulta las respuestas cada 5 segundos, como ya hacen `coord run` y el tablero, y termina cuando hay algo que decir. Lo que imprime es lo que el agente lee al despertar.

| Situación | Qué hace | Código |
| --- | --- | --- |
| Hay una respuesta nueva o cambiada | Dice «Hay una respuesta nueva. Corra: coord answers» y termina | 0 |
| Al empezar no hay preguntas sin aplicar | Lo dice y termina | 0 |
| Ya hay otra espera viva de esa sesión | Lo dice y termina, sin tocar a la otra | 0 |
| La sesión de la herramienta se cerró | Termina sin decir nada | 0 |
| Pasaron 12 horas | Pide volver a dejarla si quedan preguntas | 75 |
| Sin red o tablero caído | Reintenta cada 5 segundos | — |
| No es Claude Code, o no se conoce el proceso de la sesión | Lo dice y termina, sin avisar que escucha | 1 |
| Credencial, puesto o sesión rechazados (401, 404, 409) | Dice qué falta y termina | 1 |
| El tablero es anterior y no trae `pending` | Dice que hay que actualizarlo y termina | 1 |

- **Nueva o cambiada**: su `id` y su fecha no están entre las que la sesión ya mostró. `coord wait` **no anota nada**: si anotara la fecha nueva mientras el agente aplica la respuesta vieja, `coord applied` mandaría esa fecha y el servidor daría por hecha la nueva. Antes de avisar vuelve a leer lo mostrado y repite la consulta, por si otra orden la mostró en ese momento.
- **Mientras corre no termina porque se acaben las preguntas**: así llega también una respuesta cambiada.
- **Sesión cerrada**: se comprueba el proceso que `coord` ya guarda al empezar. La sesión se fija al arrancar y no se vuelve a buscar.
- **Una por sesión**: un archivo bloqueado por el sistema, que se suelta solo si `coord wait` muere.

*Alternativas:*
- Retener el pedido en el servidor hasta 50 segundos: menos pedidos, pero hay que resolver los cortes del proxy, el cierre del servidor y las respuestas que llegan justo antes. La meta de 10 segundos se cumple igual.
- *Webhook*: la PC tendría que recibir conexiones de internet.
- *WebSocket*: aporta poco para un aviso cada tanto.
- *Servidor MCP*: no todas las herramientas despiertan al agente con un aviso suyo.

### 2. La skill en Claude Code

- `coord start`, `report`, `ask` y `answers` miran si hay una espera viva. Si hay preguntas sin aplicar y nadie escucha, piden dejar `coord wait` en segundo plano. La skill dice que se haga caso a ese pedido.
- Al despertar con una respuesta, corre `coord answers`, la aplica y sigue lo que esa orden le pida.
- Si terminó con 1, no lo relanza por su cuenta: solo si otra orden de `coord` se lo pide.
- Los subagentes no escuchan: comparten la sesión del principal y le quitarían la respuesta.
- La alarma de la skill queda solo para el reporte de la hora.

### 3. Un agente bloqueado pregunta

La skill pide `coord ask` cuando el agente no puede seguir sin la persona, además de reportarse bloqueado. La pregunta ya avisa, ya entra en el resumen de la noche y se puede responder.

Se descartó avisar desde el servidor cuando el estado pasa a bloqueado: el reporte solo trae un texto libre, así que no se sabe si es el mismo bloqueo, y sonaría doble cuando además hay pregunta. A cambio, depende de que el agente siga la skill.

### 4. Reporte cada hora

Sale solo si el ensayo de la tarea 1.1 pasa. Si falla, no se cambia el horario sin volver a preguntarle a la persona; la decisión 3 sale igual.

**No se programó** (2026-12-31): el horario sigue a las :00 y las :30. Lo que sigue describe el plan.

`Clock` usa solo las :00. El modo «disponible» sigue sirviendo para que los avisos suenen dentro de la ventana de silencio. Si la ventana termina a las 08:30, el resumen puede llegar a las 09:00.

### 5. Quién escucha

El servidor guarda en memoria la última consulta de `coord wait` de cada puesto. Vale 15 segundos. Si se reinicia, se completa sola en la consulta siguiente.

## Contrato de la API

- `POST /api/v1/answers`: campo opcional `listening`, que solo `coord wait` manda y siempre en «sí». La respuesta agrega `pending`: cuántas preguntas del puesto siguen sin aplicar, respondidas o no, sin contar las cerradas. Con `listening` no se toca `seen_at`.
- `GET /api/ui/board`: cada puesto trae `listening` (sí o no).
- `next_report_at` cae siempre a las :00.

## Risks / Trade-offs

- [Claude Code no retoma la sesión] → se ensaya antes de escribir nada. Si falla en la terminal, se detiene este cambio salvo la decisión 3, y se vuelve a hablar con la persona. Si funciona solo en una de las formas de usarlo, los README dicen en cuál.
- [La persona se equivoca al responder] → el agente la aplica en segundos. Puede cambiarla y el agente recibe la nueva, pero lo hecho queda hecho.
- [En Windows, una espera viva mantiene `coord.exe` abierto] → el instalador le cambia el nombre al programa en uso antes de poner el nuevo. Falta probarlo en Windows.
- [El agente sigue solo de noche] → es lo pedido. Aplica la respuesta y continúa con lo suyo. Para que no escuche, se le pide al agente o se cierra la sesión.
- [Muchos agentes escuchando] → con 50 son 10 pedidos cortos por segundo; se mide.
- [Un `coord` anterior dice «cada 30 minutos»] → se acepta hasta que se actualice; la hora del próximo reporte que muestra es la correcta.
- [Un texto ajeno que parezca una respuesta] → `coord wait` solo muestra respuestas del propio puesto, con el formato de hoy.

## Migration Plan

Servidor, `coord` con la skill y después la web, que entrega los instaladores. No cambia la base, así que para volver atrás alcanza con la versión anterior de cada parte.
