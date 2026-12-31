# Spec Delta

## Purpose

Permite que la persona detenga desde cualquier lugar un proceso o un contenedor que está ocupando una de sus PCs, sin poder correr otra cosa.

## ADDED Requirements

### Requirement: Stop a process or a container
La persona MUST poder detener, desde el detalle de una PC, un proceso suyo o un contenedor de Docker. Con la PC conectada, el pedido MUST cumplirse en 15 segundos como máximo, y la web MUST decir si se detuvo o por qué no.

#### Scenario: Stop a process from the phone
- **WHEN** la persona detiene desde el celular un proceso y lo confirma
- **THEN** el proceso termina en esa PC y la web dice «Detenido»

#### Scenario: Stop a container
- **WHEN** la persona detiene un contenedor
- **THEN** el contenedor queda detenido, sin borrarse, y sale de los que corren

#### Scenario: It was already gone
- **WHEN** el proceso terminó solo antes de que llegara el pedido
- **THEN** la web dice que ya no estaba, y no se detiene ningún otro

### Requirement: Nothing is stopped by mistake
Detener MUST pedir confirmación, con el nombre de lo que se va a detener y qué se pierde. Un número de proceso que ahora usa otro programa SHALL NOT detenerse.

#### Scenario: Reused number
- **WHEN** el proceso elegido terminó y su número lo tomó otro programa
- **THEN** ese otro programa sigue corriendo

#### Scenario: Stop an agent
- **WHEN** la persona va a detener el proceso de un agente
- **THEN** la confirmación dice qué agente es y que su sesión se va a cerrar

#### Scenario: Double tap
- **WHEN** la persona toca dos veces «Detener»
- **THEN** se manda un solo pedido

### Requirement: Ask first, then force
Detener un proceso MUST pedirle primero que se cierre. Si a los 10 segundos sigue abierto, la web MUST decirlo y ofrecer «Forzar», con su propia confirmación. SHALL NOT forzarse solo.

#### Scenario: Program that does not close
- **WHEN** un proceso ignora el pedido de cerrarse
- **THEN** sigue corriendo, y la web ofrece forzarlo y avisa que puede perderse lo que no guardó

### Requirement: What cannot be stopped
La web MUST mostrar sin botón, y la PC MUST rechazar, los procesos de otro usuario o del sistema, los de la sesión del escritorio y el propio monitor.

#### Scenario: System process
- **WHEN** la persona mira un proceso del sistema
- **THEN** ve su uso y que no se puede detener desde Coord

#### Scenario: Forged order
- **WHEN** llega a la PC un pedido para detener el escritorio o el monitor
- **THEN** la PC lo rechaza y sigue igual

### Requirement: Off until the person turns it on
Detener MUST venir apagado y activarse en la terminal de cada PC. MUST poder apagarse ahí con una orden. Actualizar `coord` SHALL NOT activarlo.

#### Scenario: Not turned on
- **WHEN** la persona mira una PC donde no lo activó
- **THEN** ve procesos y contenedores sin botones, y la orden para activarlo

#### Scenario: Turned off with an order on its way
- **WHEN** la persona lo apaga en la PC y llega un pedido
- **THEN** la PC lo rechaza

### Requirement: Only the person
Solo la persona, con su sesión de la web, MUST poder pedirlo. Una credencial de agente o de monitor SHALL NOT poder crear un pedido.

#### Scenario: Agent tries
- **WHEN** un agente usa su credencial para detener algo
- **THEN** el servidor lo rechaza y no llega ningún pedido a la PC

### Requirement: An order is carried out once or not at all
Un pedido que la PC no recogió en 1 minuto MUST vencer, y la web MUST decirlo. SHALL NOT cumplirse después ni repetirse solo.

#### Scenario: PC without network
- **WHEN** la persona detiene algo con la PC sin red y la red vuelve 10 minutos después
- **THEN** no se detiene nada, y la web dice que la PC no contestó

### Requirement: Start a stopped container again
Un contenedor detenido desde la web MUST poder iniciarse de nuevo desde ahí durante 24 horas, mientras exista.

#### Scenario: Stopped the wrong one
- **WHEN** la persona detuvo un contenedor por error y toca «Iniciar de nuevo»
- **THEN** el mismo contenedor vuelve a correr
