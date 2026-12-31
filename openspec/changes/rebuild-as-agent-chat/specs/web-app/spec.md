# Spec Delta

## Purpose

Define cómo la persona dirige a sus agentes desde la web, con las mismas posibilidades en el celular y en la computadora.

## ADDED Requirements

### Requirement: Four places
La web MUST tener cuatro lugares: «Para usted», «Chats», «Tablero» y «PCs». Ajustes y búsqueda MUST estar siempre a un toque. Cada lugar, chat y PC MUST tener su propia dirección, y el botón «atrás» MUST volver a donde estaba.

#### Scenario: Reload inside a chat
- **WHEN** la persona recarga la página o comparte la dirección entre sus dispositivos
- **THEN** se abre el mismo chat

#### Scenario: Back on the phone
- **WHEN** la persona abre un chat desde «Para usted» y toca «atrás»
- **THEN** vuelve a «Para usted», en el mismo punto

#### Scenario: Address that does not exist
- **WHEN** la persona abre una dirección que la web no tiene
- **THEN** la web lo dice y ofrece volver

### Requirement: What needs the person comes first
«Para usted» MUST reunir, de todos los proyectos, y en este orden, las preguntas urgentes, las demás preguntas, las pruebas cortadas, lo importante sin leer y los mensajes de agentes sin leer. En cada grupo MUST ir primero lo más viejo. MUST poder resolverse ahí mismo.

#### Scenario: Answer without leaving
- **WHEN** hay una pregunta sin responder
- **THEN** la persona la responde desde «Para usted», sin abrir otra pantalla

#### Scenario: Urgent question
- **WHEN** un agente deja una pregunta urgente y hay otras más viejas que no lo son
- **THEN** la urgente aparece primera

#### Scenario: Nothing pending
- **WHEN** no hay nada que la necesite
- **THEN** la pantalla lo dice en una línea y ofrece ver los chats

### Requirement: Projects group their agents
«Chats» MUST agrupar por proyecto a sus agentes, de cualquier herramienta y PC. Cada agente MUST mostrar su sección, herramienta, PC, si está escuchando, lo último que pasó con su hora y cuánto hay sin leer.

#### Scenario: One project, two tools
- **WHEN** un proyecto tiene un agente de Claude Code en una PC y otro de Antigravity en otra
- **THEN** los dos aparecen en el mismo proyecto, cada uno con su herramienta y su PC

#### Scenario: Two agents alike
- **WHEN** dos agentes de un proyecto tienen la misma sección
- **THEN** se distinguen por su herramienta y su PC

### Requirement: Board of tasks
«Tablero» MUST mostrar las tareas en marcha, por hacer y terminadas, por proyecto o de todos, con el avance hacia el objetivo de cada agente. Desde una tarea MUST poder abrirse su chat.

#### Scenario: From a task to its chat
- **WHEN** la persona toca una tarea terminada
- **THEN** ve su detalle y puede abrir el chat en el momento en que terminó

#### Scenario: Not measured yet
- **WHEN** un agente no reportó cuánto trabajo hay
- **THEN** se lee «Sin medir todavía», sin barra de avance

### Requirement: PCs at hand
«PCs» MUST mostrar de cada una la memoria, el procesador, la temperatura, sus programas y sus pruebas, y MUST permitir adelantar una que espera, liberar una reserva y cambiar los límites. En la computadora, los recursos de la PC de un agente MUST poder verse junto a su chat.

#### Scenario: Move a test forward
- **WHEN** la persona adelanta desde el celular una prueba que espera
- **THEN** queda primera sin cortar las que corren

#### Scenario: No sensor
- **WHEN** la PC no tiene un sensor confiable
- **THEN** dice «Sin sensor» y no un número

### Requirement: The phone does everything
Todo lo que se puede hacer en la computadora MUST poder hacerse a 360 px de ancho, sin desplazarse de costado. En el celular el menú MUST estar abajo, con ícono y nombre. La caja de escribir y su botón SHALL NOT quedar tapados por el teclado.

#### Scenario: Writing with the keyboard open
- **WHEN** la persona escribe o dicta con su teclado en un chat
- **THEN** ve lo que escribe, el último mensaje y el botón de enviar

#### Scenario: Same work on both
- **WHEN** se recorre la lista de acciones de la web a 360 y a 1440 px
- **THEN** todas se pueden completar en los dos

### Requirement: Short first
Cada pregunta y tarea MUST mostrar primero lo que se pide o lo que pasó. Un mensaje de más de 600 letras MUST mostrarse recortado. El resto MUST abrirse al tocar. Los textos de la web MUST ser cortos, en español simple y de usted.

#### Scenario: Long context
- **WHEN** un agente pregunta con un contexto de 2000 letras
- **THEN** a 360 px se ven sin desplazarse la pregunta y la opción recomendada, y el contexto se abre al tocar

### Requirement: Always current, never invented
La web MUST actualizarse sola en 5 segundos como máximo. Si pierde la conexión, MUST decir desde cuándo y conservar lo último y lo que la persona estaba escribiendo. SHALL NOT mostrar datos supuestos.

#### Scenario: No signal on the street
- **WHEN** el celular pierde la red
- **THEN** la persona sigue viendo lo último, con un aviso de desde cuándo, y su borrador no se pierde

### Requirement: Same brand
Todas las pantallas MUST usar el logo y los colores de Coord, en claro y en oscuro.

#### Scenario: Signing in at night
- **WHEN** la persona abre la entrada con el sistema en modo oscuro
- **THEN** ve el logo y los colores de Coord en su versión oscura

### Requirement: Comfortable and accessible
Los botones MUST medir al menos 48 px de alto al tacto y 40 px con mouse. Los textos MUST tener contraste de 4,5:1, y los íconos y bordes de controles, de 3:1, en claro y en oscuro. SHALL NOT distinguirse un estado solo por el color. Todo MUST poder usarse con teclado.

#### Scenario: Dark mode
- **WHEN** el sistema está en modo oscuro
- **THEN** todas las pantallas cumplen los mismos contrastes

### Requirement: Existing connections keep working
La dirección para aprobar una PC, los instaladores y los avisos ya activados en cada dispositivo MUST seguir funcionando después del cambio.

#### Scenario: Approving a PC
- **WHEN** un `coord` anterior muestra el enlace para aprobar una PC
- **THEN** el enlace abre la aprobación en la web nueva

#### Scenario: Phone with notifications on
- **WHEN** se publica la web nueva
- **THEN** el celular sigue recibiendo avisos sin activarlos otra vez

#### Scenario: Old notification
- **WHEN** la persona toca un aviso que llegó antes de publicar la web nueva
- **THEN** se abre «Para usted»
