# Propuesta

## Why

La persona puede escribirle a un agente cerrado, pero el mensaje espera hasta que alguien abra esa terminal. Fuera de la oficina no puede hacerlo, y tampoco sabe si el agente está abierto.

## What Changes

Segunda de tres entregas. Va después de `rebuild-as-agent-chat` y antes de `remote-commands`.

- **Abierto o cerrado**: cada chat dice si la sesión del agente está abierta en su PC o, si no se sabe, por qué.
- **Revivir**: un botón abre de nuevo al agente en su PC, en su carpeta y con la misma conversación, y el agente lee los mensajes que lo esperaban.
- El monitor de la PC, que hoy solo mide, también cumple ese pedido.
- **Primero se ensaya.** Si una herramienta no se puede revivir de forma confiable, esta entrega sale sin ella y se le avisa a la persona.

## Capabilities

### New Capabilities

- `agent-sessions`: saber si la sesión de un agente está abierta y revivirla.

### Modified Capabilities

- `pc-monitor`: además de medir, informa qué sesiones están abiertas y cumple los pedidos de la persona.

## Impact

- **Programa**: `cli/src/monitor.rs`, `identity.rs`, `config.rs` y `board.rs`.
- **API y base**: una tabla de pedidos, columnas nuevas en puestos y PCs, y rutas nuevas. Un `coord` anterior sigue funcionando; sus agentes dicen «Sin datos».
- **Web**: estado y botón en el chat, en el lugar que reservó `rebuild-as-agent-chat`. La persona aprueba sus pantallas antes de programarlas.
- **Alcance**: solo Linux, donde existe el monitor, y con la sesión gráfica iniciada. Claude Code y, si pasa el ensayo, Antigravity.
- **Seguridad**: quien entre a la cuenta de la persona puede abrir en la PC una herramienta que ella ya usaba, con un texto fijo. No puede elegir qué se ejecuta.
