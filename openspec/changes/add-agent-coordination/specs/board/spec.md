# Spec Delta

## Purpose

Reúne en una sola pantalla lo que hacen todos los agentes, con el mismo formato para cada proyecto y PC, y se mantiene corta: muestra lo vigente y lo que la persona todavía no leyó.

## ADDED Requirements

### Requirement: Only the person enters
El tablero MUST pedir usuario y contraseña, y MUST frenar los intentos repetidos desde una misma dirección IP. Una credencial de agente SHALL NOT servir para ver ni usar el tablero.

#### Scenario: Repeated failures
- **WHEN** alguien falla la contraseña cinco veces en un minuto
- **THEN** los intentos siguientes desde su dirección IP se rechazan hasta que pase el minuto, aunque la contraseña sea correcta

#### Scenario: Agent credential on the board
- **WHEN** un agente usa su credencial para pedir los datos del tablero
- **THEN** el servidor lo rechaza

### Requirement: One filterable view
El tablero MUST mostrar todos los puestos en una sola vista con el mismo formato, y MUST poder filtrarla por proyecto, agente y PC. En el filtro, cada agente es un puesto y MUST nombrarse por su sección y su herramienta.

#### Scenario: Filter by project
- **WHEN** la persona elige un proyecto
- **THEN** las tarjetas, las decisiones, los contadores y la barra de avance muestran solo ese proyecto

#### Scenario: Shared address
- **WHEN** la persona recarga la página con un filtro puesto
- **THEN** el filtro se mantiene

### Requirement: Header with the state of the work
La cabecera MUST mostrar la última actualización, la hora exacta del próximo reporte, los contadores (en marcha, por hacer, terminadas y decisiones sin responder) y la barra de avance: la suma de lo hecho sobre la suma del total de los puestos visibles. Sin total, no hay barra.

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
La persona MUST poder marcar una tarjeta o todas como leídas, y deshacerlo. Al leerla, una tarjeta terminada, o que el último reporte ya no trae, MUST salir de la vista; una en marcha o por hacer MUST quedar atenuada en su columna y, si era importante, salir del bloque destacado. «Marcar todo como leído» afecta solo a tarjetas.

#### Scenario: Mark all with a filter
- **WHEN** la persona filtra por un proyecto y toca «Marcar todo como leído»
- **THEN** se marcan solo las tarjetas de ese proyecto

#### Scenario: Read card changes
- **WHEN** una tarjeta leída cambia de título, de columna o pasa a ser importante
- **THEN** vuelve a figurar como no leída

### Requirement: Highlighted block
El tablero MUST mostrar arriba lo importante sin leer y las decisiones sin responder, con lo urgente primero.

#### Scenario: Nothing pending
- **WHEN** no hay nada importante sin leer ni decisiones sin responder
- **THEN** el bloque lo dice en una línea y no ocupa más espacio

### Requirement: Late agents are visible
El tablero MUST marcar como atrasado al agente trabajando, esperando o bloqueado (`working`, `waiting` o `blocked`) que no reportó 6 minutos después de su horario, y MUST decir cuándo reportó por última vez.

#### Scenario: Missed report
- **WHEN** son las 14:36 y el último reporte de un agente en marcha fue a las 14:01
- **THEN** el tablero lo muestra como atrasado desde las 14:01

#### Scenario: Agent with nothing to do
- **WHEN** un agente que reportó que terminó o que no tiene tareas (`done` o `idle`) no vuelve a reportar
- **THEN** el tablero no lo marca como atrasado

### Requirement: Works on a phone
El tablero MUST poder usarse completo en una pantalla de 360 px de ancho.

#### Scenario: Answering from the phone
- **WHEN** la persona abre el tablero a 360 px
- **THEN** puede leer, filtrar, marcar como leído y responder decisiones sin desplazarse de costado
