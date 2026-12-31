# Propuesta

## Why

Varios agentes de IA trabajan a la vez en proyectos y PCs distintos, y la persona tiene que revisar un tablero por proyecto para saber qué pasa y qué le piden decidir. Además, una PC se colgó por correr demasiadas pruebas en paralelo: ningún agente sabía cuánta RAM iban a usar los demás.

## What Changes

- **Un solo tablero** para todos los proyectos, agentes y PCs, con el mismo formato, filtros, avance y tarjetas que no se acumulan. Cada proyecto va en su propia sección, sin mezclarse con los demás.
- **Un objetivo por agente**, como «Resolver todas las issues» o «Llegar al MVP», con una barra que muestra cuánto lleva.
- **Login por terminal**, como el de Claude: el agente corre `coord login`, la persona aprueba un código desde el navegador o el celular y la terminal queda conectada. Nadie copia claves.
- **Identidad que no se mezcla**: cada puesto es una PC, una carpeta de proyecto y una sección. Un puesto tiene una sola sesión a la vez. La herramienta (Claude Code, Codex, OpenCode, Gemini), el modelo y la rama se muestran, pero no definen el puesto.
- **Subagentes bajo su maestro**: el maestro reporta y pregunta; los subagentes solo reservan RAM y CPU, y aparecen dentro del puesto del maestro.
- **Bandeja de decisiones**: los agentes preguntan ahí, solo la persona responde, y los agentes aplican la respuesta y limpian.
- **Reservas de RAM y CPU por PC**: ninguna prueba arranca sin cupo, una sola prueba pesada a la vez, liberación automática aunque la prueba, el agente o la PC fallen, y corte de la prueba que más se pasó si la PC se queda sin RAM.
- **Reportes a las :00 y las :30**, cada hora cuando la persona no está disponible (22:00 a 08:00 o modo viaje).
- **Notificaciones push** en el celular para decisiones y alertas.
- **Programa `coord` y skill `coord-agent`** para que cualquier agente se sume con una línea.
- **Despliegue en Coolify**, con README en inglés y en español.

Fuera de esta entrega, como propuestas para después: comprobar Codex, OpenCode y Gemini de punta a punta (el contrato ya los admite), migrar los tableros anteriores, avisos por Telegram, obligar a pasar por `coord` con hooks, y un dominio propio.

## Capabilities

### New Capabilities

- `agent-identity`: conexión por terminal, credenciales por PC y herramienta, puestos, sesiones y subagentes.
- `board`: reportes de los agentes, tarjetas, lectura, filtros, avance y agentes atrasados.
- `decisions`: preguntas de los agentes, respuestas de la persona y su aplicación.
- `resource-leases`: reservas de RAM y CPU por PC, cola, liberación y protección de la PC.
- `report-schedule`: horarios exactos de reporte y ventana de disponibilidad.
- `notifications`: avisos push en los dispositivos de la persona.

### Modified Capabilities

Ninguna: el proyecto es nuevo.

## Impact

- **Repositorio público nuevo** con `api/` (Laravel para Rust), `web/` (Astro y React), `cli/` (Rust) y `skill/`. No lleva claves, direcciones de servidores ni nombres de otros proyectos.
- **Servidor compartido con aplicaciones en producción**: dos contenedores con límite de memoria. Ningún programa en Rust se compila ahí: el binario de la API sale de GitHub Actions.
- **Cada PC**: el programa `coord`, la carpeta `~/.coord` y la skill en las carpetas de los agentes.
- **Código previo**: `api/` tiene un borrador de tablas, modelos, horario y reservas escrito antes de esta propuesta. Se ajusta a ella; lo que no encaje se reemplaza.
