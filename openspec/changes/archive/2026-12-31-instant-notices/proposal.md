# Propuesta

## Why

Cuando la persona responde, el agente se entera recién en su próximo reporte, hasta media hora después. Mientras tanto, los reportes cada media hora interrumpen sin aportar.

## What Changes

- **En Claude Code, la respuesta llega en segundos** y el agente sigue solo, sin que la persona le escriba.
- **Un agente bloqueado pregunta**: si no puede seguir sin la persona, deja una pregunta, que ya avisa en el momento y se puede responder desde el celular.
- **El reporte programado pasa a ser cada hora**, siempre en punto, si el ensayo con Claude Code sale bien.
- **El tablero dice quién escucha**: si el agente recibirá la respuesta al momento o en su próximo reporte.

Codex, OpenCode y Cursor van después, un cambio por herramienta, cada uno con un ensayo hecho en la herramienta real. Hasta entonces las reciben en su próximo reporte, que puede tardar hasta 60 minutos en vez de 30. La persona lo aceptó al pedir el reporte cada hora.

## Capabilities

### New Capabilities

- `agent-notices`: cómo se entera un agente de lo que respondió la persona.

### Modified Capabilities

- `report-schedule`: sin cambios por ahora. El reporte solo a las :00 no se programó, porque dependía del ensayo de la tarea 1.1; sigue a las :00 y las :30.
- `board`: agentes atrasados con el horario nuevo, y quién escucha.

## Impact

- **API**: un campo opcional en la consulta de respuestas, el horario y un dato por puesto. Sin cambios en la base.
- **Programa**: orden `coord wait` y textos del horario.
- **Instalador de Windows**: actualiza aunque `coord` esté en uso.
- **Web**: indicador de quién escucha y textos del horario.
- **Skill y README**.
- Cambia requisitos de `add-agent-coordination`, que se archiva antes que este. Conviene después de `cli-multiplatform`, que mueve archivos de `cli/src/`.
- Las versiones anteriores siguen funcionando, con reporte cada hora.
