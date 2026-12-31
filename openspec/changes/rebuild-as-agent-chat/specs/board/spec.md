# Spec Delta

## MODIFIED Requirements

### Requirement: A report replaces the previous one
Cada reporte MUST reemplazar las tarjetas anteriores de su puesto en el tablero. Una tarjeta importante que la persona no leyó MUST quedarse hasta que la lea, aunque el reporte ya no la traiga. Lo que sale del tablero MUST quedar en el historial del chat.

#### Scenario: Card no longer reported
- **WHEN** un reporte no trae una tarjeta que estaba en el anterior
- **THEN** esa tarjeta desaparece del tablero y sigue en el historial de su agente

#### Scenario: Unread important card
- **WHEN** un reporte no trae una tarjeta importante que la persona no leyó
- **THEN** la tarjeta sigue en el tablero hasta que la persona la marque como leída

#### Scenario: Same report twice
- **WHEN** un agente manda dos veces el mismo reporte
- **THEN** el tablero queda igual que después del primero

### Requirement: Mark as read
La persona MUST poder marcar una tarjeta o todas como leídas, y deshacerlo. Al leerla, una tarjeta MUST salir de «Para usted», y si estaba terminada, también del tablero. La web MUST decir dónde quedó y MUST permitir abrirla ahí.

#### Scenario: Where did it go
- **WHEN** la persona marca como leída una tarea terminada
- **THEN** la web dice que quedó en el chat de ese agente, con un botón para verla y otro para deshacer

#### Scenario: Reading the chat is not enough
- **WHEN** la persona abre el chat de un agente con una tarjeta importante sin leer
- **THEN** la tarjeta sigue en «Para usted» hasta que la marque como leída

#### Scenario: Mark all with a filter
- **WHEN** la persona filtra por un proyecto y toca «Marcar todo como leído»
- **THEN** se marcan solo las tarjetas de ese proyecto

#### Scenario: Read card changes
- **WHEN** una tarjeta leída cambia de título, de columna o pasa a ser importante
- **THEN** vuelve a figurar como no leída

## REMOVED Requirements

### Requirement: One filterable view
**Reason**: La vista única se reemplaza por proyectos con sus chats y un tablero aparte.
**Migration**: `web-app`, «Projects group their agents» y «Board of tasks».

### Requirement: Header with the state of the work
**Reason**: La cabecera con contadores pertenece al diseño que se borra.
**Migration**: `web-app`, «What needs the person comes first» y «Board of tasks». La hora del próximo reporte se ve en el detalle de cada agente.

### Requirement: Highlighted block
**Reason**: Lo pendiente pasa a tener su propio lugar.
**Migration**: `web-app`, «What needs the person comes first».

### Requirement: Works on a phone
**Reason**: Limitaba el celular a leer y responder.
**Migration**: `web-app`, «The phone does everything».

### Requirement: Interface follows the design rules
**Reason**: Describe pantallas y reglas que se borran.
**Migration**: `web-app`, «Same brand» y «Comfortable and accessible».
