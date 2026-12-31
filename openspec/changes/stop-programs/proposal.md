# Propuesta

## Why

El monitor dice qué programas usan la PC, pero no muestra los contenedores de Docker ni deja hacer nada: si algo la está ahogando, la persona tiene que ir hasta esa computadora. Hoy una regla lo prohíbe a propósito: «El tablero SHALL NOT poder cerrar programas de la PC». La persona pidió cambiarla el 2026-12-31.

## What Changes

- **Ver los procesos.** Al tocar un programa se ven sus procesos: cuánta RAM y CPU usa cada uno, desde cuándo corre y en qué proyecto está.
- **Ver los contenedores de Docker**: nombre, imagen, proyecto, RAM y CPU.
- **Detener** un proceso o un contenedor desde la web, en la computadora o en el celular. Lo cumple `coord` en esa PC. Siempre se confirma, y la web dice si se detuvo o por qué no.
- **Forzar**, solo si no se cerró por las buenas. **Iniciar de nuevo** un contenedor que se detuvo desde la web.
- **Viene apagado.** Se activa una vez en cada PC, con `coord monitor stop on`.
- Un agente no puede usarlo.

## Capabilities

### New Capabilities

- `remote-stop`: detener desde la web un proceso o un contenedor de una PC.

### Modified Capabilities

- `pc-monitor`: muestra procesos y contenedores, y deja de prohibir que se cierren programas.

## Impact

- **Programa**: `cli/src/monitor.rs` y `tasks.rs`, y la orden `coord monitor stop on|off`. Sin dependencias nuevas.
- **API y base**: la tabla `orders`, columnas en `hosts` y rutas nuevas. Un `coord` anterior sigue informando igual.
- **Web**: la parte «Programas» de cada PC.
- **Otros cambios**: va antes que `revive-agents`, que ya planeaba la tabla `orders`. Este cambio la crea y aquel la amplía.
- **Seguridad**: con esto activado, quien entre a la cuenta de la persona puede detener sus programas en esa PC, aunque no correr otros. El nombre de la última carpeta de cada proceso sale de la PC; los argumentos y las rutas, no.
- **Alcance**: solo Linux, donde existe el monitor.
