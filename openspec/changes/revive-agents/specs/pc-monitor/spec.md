# Spec Delta

## MODIFIED Requirements

### Requirement: Only names and use leave the PC
El monitor MUST enviar solo las medidas de la PC, qué sesiones de agentes están abiertas, el resultado de lo que la persona pidió y, de cada programa, su nombre, su grupo, cuántos procesos tiene y su uso de RAM y CPU. SHALL NOT enviar los argumentos, los títulos de ventana, las rutas ni el contenido de ningún archivo. El tablero SHALL NOT poder cerrar programas de la PC.

#### Scenario: Secret in a command
- **WHEN** un programa recibió una clave como argumento
- **THEN** esa clave no sale de la PC

## ADDED Requirements

### Requirement: The monitor carries out the person's orders
El monitor MUST recoger en 10 segundos como máximo, con la PC conectada, lo que la persona pidió para esa PC. Lo que abre por un pedido SHALL NOT cerrarse cuando el monitor se reinicia o se quita.

#### Scenario: Monitor restarts
- **WHEN** el monitor se actualiza y se reinicia con un agente revivido trabajando
- **THEN** el agente sigue abierto

#### Scenario: Older monitor
- **WHEN** la PC tiene un monitor que no sabe cumplir pedidos
- **THEN** la web dice que hay que actualizar `coord` en esa PC

### Requirement: An old order does not run
Un pedido que la PC no recogió en 2 minutos MUST vencer, y la web MUST decirlo. SHALL NOT cumplirse cuando la PC vuelva.

#### Scenario: PC off
- **WHEN** la persona pide algo con la PC apagada y la enciende una hora después
- **THEN** no se abre ni se corre nada, y el chat dice que el pedido venció

### Requirement: An order runs at most once
Cada pedido MUST cumplirse una vez como máximo. Si no se sabe si se cumplió, la web MUST decirlo y SHALL NOT repetirlo sola.

#### Scenario: Connection lost after picking it up
- **WHEN** la PC recoge un pedido y se corta la conexión antes de avisar el resultado
- **THEN** no se repite, y el chat muestra el resultado cuando la PC vuelve o dice que no se sabe
