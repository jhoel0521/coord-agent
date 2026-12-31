# board Specification

## Purpose

Reúne en una sola pantalla lo que hacen todos los agentes, con el mismo formato para cada proyecto y PC, y se mantiene corta: muestra lo vigente y lo que la persona todavía no leyó.

## Requirements

### Requirement: Only the person enters
El tablero MUST pedir usuario y contraseña, y MUST frenar los intentos repetidos desde una misma dirección IP. Una credencial de agente SHALL NOT servir para ver ni usar el tablero.

#### Scenario: Repeated failures
- **WHEN** alguien falla la contraseña cinco veces en un minuto
- **THEN** los intentos siguientes desde su dirección IP se rechazan hasta que pase el minuto, aunque la contraseña sea correcta

#### Scenario: Agent credential on the board
- **WHEN** un agente usa su credencial para pedir los datos del tablero
- **THEN** el servidor lo rechaza

### Requirement: The board always opens
Una PC SHALL NOT poder dejar el tablero sin abrir, mande lo que mande. Los datos imposibles o que pasen los topes MUST rechazarse con el motivo.

#### Scenario: Impossible data
- **WHEN** una PC manda una temperatura infinita, bytes que no son texto o más preguntas que el tope
- **THEN** el servidor lo rechaza, y la persona sigue viendo el tablero y puede revocar esa PC

### Requirement: One filterable view
El tablero MUST mostrar todos los puestos en una sola vista con el mismo formato, y MUST poder filtrarla por proyecto, agente y PC. Cada proyecto MUST tener su propia sección, con sus agentes, su avance y sus tarjetas, y SHALL NOT mezclarse con las de otro. En el filtro, cada agente es un puesto y MUST nombrarse por su sección y su herramienta.

#### Scenario: Two projects at once
- **WHEN** hay agentes trabajando en dos proyectos
- **THEN** el tablero muestra dos secciones, cada una con sus agentes, su avance y sus tres columnas

#### Scenario: Filter by project
- **WHEN** la persona elige un proyecto
- **THEN** las tarjetas, las decisiones, los contadores y la barra de avance muestran solo ese proyecto

#### Scenario: Shared address
- **WHEN** la persona recarga la página con un filtro puesto
- **THEN** el filtro se mantiene

### Requirement: Every agent has a goal
Cada puesto MUST tener un objetivo escrito por su agente, como «Resolver todas las issues» o «Llegar al MVP». El tablero MUST mostrarlo junto al agente con una barra de avance: lo hecho sobre el total que el agente reporta.

#### Scenario: Progress toward the goal
- **WHEN** un agente con el objetivo «Resolver todas las issues» reporta 12 de 30
- **THEN** su fila muestra el objetivo, «12 de 30» y la barra al 40 %

#### Scenario: Start without a goal
- **WHEN** una sesión toma un puesto nuevo sin decir su objetivo
- **THEN** el servidor la rechaza y la terminal muestra cómo agregarlo

#### Scenario: Next session keeps the goal
- **WHEN** otra sesión retoma un puesto sin decir un objetivo
- **THEN** el puesto conserva el que tenía

#### Scenario: Not measured yet
- **WHEN** un agente todavía no sabe cuánto trabajo hay y reporta un total de cero
- **THEN** su fila muestra el objetivo y «Sin medir todavía», sin barra

### Requirement: Header with the state of the work
La cabecera MUST mostrar la última actualización, la hora exacta del próximo reporte y los contadores (en marcha, por hacer, terminadas y decisiones sin responder). Cada proyecto MUST mostrar sus contadores y su barra de avance: la suma de lo hecho sobre la suma del total de sus puestos visibles. Sin total, no hay barra.

#### Scenario: Progress does not go back
- **WHEN** se limpian tarjetas terminadas
- **THEN** la barra de avance no baja, porque usa lo hecho y el total que reporta cada agente

### Requirement: A report replaces the previous one
Cada reporte MUST reemplazar las tarjetas anteriores de su puesto. Una tarjeta importante que la persona no leyó MUST quedarse hasta que la lea, aunque el reporte ya no la traiga.

#### Scenario: Card no longer reported
- **WHEN** un reporte no trae una tarjeta que estaba en el anterior
- **THEN** esa tarjeta desaparece del tablero

#### Scenario: Unread important card
- **WHEN** un reporte no trae una tarjeta importante que la persona no leyó
- **THEN** la tarjeta sigue en el tablero hasta que la persona la marque como leída

#### Scenario: Same report twice
- **WHEN** un agente manda dos veces el mismo reporte
- **THEN** el tablero queda igual que después del primero

### Requirement: Cards in three columns
Las tarjetas MUST repartirse en «En marcha», «Por hacer» y «Terminado», y MUST mostrar título, resumen, proyecto, agente, PC, sección, tiempo estimado y referencia cuando el agente los envió.

#### Scenario: Card without optional data
- **WHEN** un agente envía una tarjeta sin tiempo estimado ni referencia
- **THEN** la tarjeta se muestra sin espacios ni etiquetas vacías

### Requirement: Mark as read
La persona MUST poder marcar una tarjeta o todas como leídas, y deshacerlo. Al leerla, una tarjeta terminada, o que el último reporte ya no trae, MUST salir de la vista; una en marcha o por hacer MUST quedar atenuada en su columna y, si era importante, salir del bloque destacado. «Marcar todo como leído» afecta solo a tarjetas y MUST estar también en cada proyecto, donde marca solo las suyas.

#### Scenario: Mark all with a filter
- **WHEN** la persona filtra por un proyecto y toca «Marcar todo como leído»
- **THEN** se marcan solo las tarjetas de ese proyecto

#### Scenario: Read card changes
- **WHEN** una tarjeta leída cambia de título, de columna o pasa a ser importante
- **THEN** vuelve a figurar como no leída

### Requirement: Agents see which tasks are taken
Un agente MUST poder ver, antes de tomar una tarea, el objetivo y las tareas en marcha de los demás puestos de su proyecto, en cualquier PC. SHALL NOT recibir las decisiones de otro puesto.

#### Scenario: Task already taken
- **WHEN** un agente consulta el estado y otro puesto de su proyecto tiene en marcha «Corregir el inicio de sesión»
- **THEN** ve esa tarea con su sección y su PC, y elige otra

#### Scenario: Another project
- **WHEN** en otra PC hay un agente de un proyecto que esta PC no tiene
- **THEN** ese puesto no aparece en su estado

### Requirement: Highlighted block
El tablero MUST mostrar arriba lo importante sin leer y las decisiones sin responder, separado por proyecto y con lo urgente primero.

#### Scenario: Nothing pending
- **WHEN** no hay nada importante sin leer ni decisiones sin responder
- **THEN** el bloque lo dice en una línea y no ocupa más espacio

### Requirement: Late agents are visible
El tablero MUST marcar como atrasado al agente trabajando, esperando o bloqueado (`working`, `waiting` o `blocked`) que no reportó 6 minutos después de su horario, y MUST decir cuándo reportó por última vez.

#### Scenario: Missed report
- **WHEN** son las 15:07 y el último reporte de un agente en marcha fue a las 14:01
- **THEN** el tablero lo muestra como atrasado desde las 14:01

#### Scenario: Not late yet
- **WHEN** son las 14:36 y el último reporte de un agente en marcha fue a las 14:01
- **THEN** el tablero no lo marca como atrasado

#### Scenario: Agent with nothing to do
- **WHEN** un agente que reportó que terminó o que no tiene tareas (`done` o `idle`) no vuelve a reportar
- **THEN** el tablero no lo marca como atrasado

### Requirement: Works on a phone
El tablero MUST poder usarse completo en una pantalla de 360 px de ancho.

#### Scenario: Answering from the phone
- **WHEN** la persona abre el tablero a 360 px
- **THEN** puede leer, filtrar, marcar como leído y responder decisiones sin desplazarse de costado

#### Scenario: Progress first on the phone
- **WHEN** la persona abre el tablero a 360 px y hay varios proyectos
- **THEN** ve el avance de cada agente, y las tareas de cada proyecto están plegadas en una fila con sus cantidades que se abre al tocar

### Requirement: Interface follows the design rules
Cada pantalla MUST cumplir los criterios de aceptación de `DESIGN.md` antes de publicarse.

#### Scenario: Signing in
- **WHEN** la persona abre el tablero sin haber iniciado sesión
- **THEN** el símbolo, el nombre, los campos y el botón comparten un mismo eje centrado, y los campos y el botón tienen el mismo ancho

#### Scenario: Control in use
- **WHEN** la persona pasa por encima, enfoca, presiona o envía con un control
- **THEN** el control muestra ese estado, y si algo falla dice qué pasó junto al campo

#### Scenario: Board on a wide screen
- **WHEN** la persona abre el tablero a 1440 px
- **THEN** la cabecera, el bloque destacado y cada proyecto empiezan y terminan en los mismos bordes

### Requirement: Shows who is listening
El tablero MUST decir en cada agente si recibe las respuestas al momento. SHALL NOT decirlo si pasaron más de 15 segundos desde su última señal de escucha.

#### Scenario: Agent listening
- **WHEN** un agente está escuchando
- **THEN** el tablero dice «Recibe respuestas al momento»

#### Scenario: Agent stops listening
- **WHEN** un agente deja de escuchar
- **THEN** en 20 segundos como máximo el tablero dice que verá la respuesta en su próximo reporte o cuando la persona le escriba
