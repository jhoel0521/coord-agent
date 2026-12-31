# Propuesta

## Why

Las herramientas les prohíben a los agentes algunos comandos, como instalar un complemento o unir un cambio en GitHub. Cuando eso los frena, la persona tiene que ir hasta esa computadora.

## What Changes

Tercera de tres entregas. Va después de `revive-agents`.

- **Una sección de comandos en cada chat**, separada de los mensajes. Muestra la PC y la carpeta donde va a correr: la persona no escribe la ruta.
- **Cualquier comando**, con el usuario de la persona. La salida se ve mientras corre y queda en el chat.
- **Protegido por quién lo manda**: viene apagado, se activa en la terminal de cada PC, pide la contraseña otra vez por 15 minutos, y se puede apagar desde el celular aunque la PC esté desconectada.
- El agente puede enterarse del resultado y seguir.

## Capabilities

### New Capabilities

- `remote-commands`: comandos que la persona corre en una PC desde la web.

### Modified Capabilities

- `pc-monitor`: puede enviar la salida de un comando que la persona corrió.

## Impact

- **Programa**: `coord monitor commands on|off|status` y un ejecutor dentro del monitor.
- **API y base**: columnas nuevas en pedidos, PCs y sesiones de la persona, y rutas nuevas.
- **Web**: la sección de comandos, en el lugar que reservó `rebuild-as-agent-chat`. La persona aprueba sus pantallas antes de programarlas.
- **Seguridad**: con los comandos activados, quien tenga la contraseña de la persona, o el control del servidor, controla esa PC por completo. La persona lo sabe y lo aceptó el 2026-12-31. La revisión externa recomendó quitar esta función; se conserva por esa decisión y se entrega aparte para no frenar lo demás.
- **Alcance**: solo Linux, donde existe el monitor, y con la sesión de la persona iniciada en esa PC.
