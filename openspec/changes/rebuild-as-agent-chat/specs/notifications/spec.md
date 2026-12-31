# Spec Delta

## MODIFIED Requirements

### Requirement: Notify what needs the person
MUST enviarse un aviso por una decisión nueva, una tarjeta importante nueva, una prueba cortada por falta de RAM y un mensaje de un agente a la persona. Al tocarlo MUST abrirse el chat en ese punto, o «Para usted» si reúne varios.

#### Scenario: New decision
- **WHEN** un agente deja una decisión y la persona está disponible
- **THEN** le llega un aviso con el proyecto y la pregunta, y al tocarlo se abre esa pregunta

#### Scenario: Several at once
- **WHEN** llegan cinco decisiones en un mismo reporte
- **THEN** la persona ve un solo aviso que dice cuántas esperan respuesta

#### Scenario: Agent answers a message
- **WHEN** un agente contesta un mensaje y la persona no tiene ese chat a la vista
- **THEN** le llega un aviso con el agente y el principio de la respuesta

#### Scenario: Chat in view
- **WHEN** un agente le escribe y la persona está mirando ese chat
- **THEN** ve el mensaje y no le llega un aviso

#### Scenario: Messages while away
- **WHEN** dos agentes le escriben mientras la persona no está disponible
- **THEN** al volver le llega un solo aviso, que cuenta esos mensajes junto con lo demás

#### Scenario: Task finished
- **WHEN** un agente termina una tarea que no es importante
- **THEN** queda en el chat y no llega ningún aviso
