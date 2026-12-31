# Spec Delta

## Purpose

Dice si la sesión de cada agente está abierta en su PC y permite volver a abrirla desde la web, con la misma conversación.

## ADDED Requirements

### Requirement: Open or closed is visible
Cada agente MUST mostrar si su sesión está abierta, cerrada o sin datos, con ícono y palabra. Un cambio MUST verse en 15 segundos como máximo con la PC conectada. Sin monitor, sin señales de la PC o sin conocer su proceso, MUST decir «Sin datos» y el motivo.

#### Scenario: Person closes the session
- **WHEN** la persona cierra la terminal de un agente
- **THEN** en 15 segundos como máximo su chat dice «Cerrado» y desde cuándo

#### Scenario: PC turned off
- **WHEN** la PC se apaga
- **THEN** sus agentes dicen «Sin datos: la PC no responde»

#### Scenario: No monitor
- **WHEN** la PC no tiene el monitor activo
- **THEN** sus agentes dicen «Sin datos: falta activar el monitor en esa PC», con la orden para hacerlo

### Requirement: Each agent registers how to continue
Al tomar su puesto, `coord` MUST guardar en la PC qué herramienta, qué conversación y qué carpeta corresponden a ese agente. El servidor SHALL NOT recibir ni mandar el comando con el que se retoma.

#### Scenario: Supported tool
- **WHEN** un agente de una herramienta comprobada toma su puesto
- **THEN** la web ofrece revivirlo cuando se cierre

#### Scenario: Tool not supported
- **WHEN** la herramienta no está comprobada o no dice cuál es su conversación
- **THEN** la web dice que ese agente no se puede revivir y por qué

### Requirement: Revive from the web
La persona MUST poder revivir un agente cerrado desde la web. MUST abrirse en su PC, en la carpeta donde trabajaba y con la misma conversación, y MUST leer primero los mensajes que quedaron esperando. Solo la persona SHALL poder pedirlo.

#### Scenario: Revive from the phone
- **WHEN** la persona toca «Revivir» en un agente cerrado y su PC está encendida con la sesión iniciada
- **THEN** en 45 segundos como máximo el chat dice «Abierto», y el agente lee sus mensajes pendientes

#### Scenario: Message to a closed agent
- **WHEN** la persona le escribe a un agente cerrado que se puede revivir
- **THEN** el chat le ofrece revivirlo

#### Scenario: Agent in a separate copy
- **WHEN** el agente trabajaba en una copia aparte del repositorio
- **THEN** se abre en esa copia; si ya no existe, no se abre nada y el chat lo dice

#### Scenario: Agent credential
- **WHEN** un agente usa su credencial para revivir a otro
- **THEN** el servidor lo rechaza

### Requirement: One session at a time
Revivir SHALL NOT abrir una segunda sesión de un agente que ya está abierto o que se está abriendo.

#### Scenario: Already open
- **WHEN** se pide revivir un agente que ya está abierto
- **THEN** no se abre otro y la web dice que ya estaba abierto

#### Scenario: Two touches
- **WHEN** la persona toca «Revivir» dos veces seguidas
- **THEN** se abre una sola sesión

### Requirement: A failed revival is explained
Si no se pudo revivir, la web MUST decir el motivo en el chat y en «Para usted», y MUST enviarse un aviso con las mismas reglas de silencio que los demás.

#### Scenario: Conversation no longer exists
- **WHEN** la herramienta se cierra apenas abre
- **THEN** el chat dice «No se pudo abrir» con el motivo probable, y no queda en «Abriendo…»

#### Scenario: Phone locked
- **WHEN** la persona pide revivir con la PC apagada y bloquea el celular
- **THEN** en 3 minutos como máximo le llega un aviso de que el pedido venció

### Requirement: Revival stays in the chat
Cada pedido de revivir MUST quedar en el historial del chat con su hora y su resultado.

#### Scenario: Looking back
- **WHEN** la persona sube en el chat de un agente que revivió ayer
- **THEN** ve cuándo lo pidió y si se abrió
