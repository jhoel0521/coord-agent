# Spec Delta

## Purpose

Permite que la persona y cada agente se escriban cuando quieran, y guarda en orden todo lo que pasó entre ellos, para que nada desaparezca sin dejar rastro.

## ADDED Requirements

### Requirement: The person writes at any time
La persona MUST poder mandarle un mensaje a cualquier agente no archivado cuando quiera, sin que él haya preguntado algo y aunque su sesión esté cerrada. Un mensaje repetido por un corte de red SHALL NOT guardarse dos veces.

#### Scenario: Message to a working agent
- **WHEN** la persona le escribe a un agente que está trabajando
- **THEN** el mensaje queda en el chat con su hora y el agente lo recibe

#### Scenario: Message to a closed agent
- **WHEN** la persona le escribe a un agente con la sesión cerrada
- **THEN** el mensaje queda guardado, el chat dice cuándo podrá leerlo, y el agente lo recibe al volver

#### Scenario: Network drops while sending
- **WHEN** se corta la red al enviar y la persona lo intenta otra vez
- **THEN** el mensaje aparece una sola vez, y si no salió, el texto escrito se conserva

### Requirement: The agent answers in the chat
Un agente MUST poder contestar un mensaje de la persona, y la contestación MUST verse unida a ese mensaje. SHALL NOT poder escribir en el chat de otro agente ni hacerse pasar por la persona.

#### Scenario: Question from the person
- **WHEN** la persona pregunta «¿Qué falta para terminar?» y el agente contesta
- **THEN** la respuesta aparece en el chat, del lado del agente, junto a la pregunta

#### Scenario: Another agent's chat
- **WHEN** un agente intenta escribir con el puesto de otra PC
- **THEN** el servidor lo rechaza

#### Scenario: Message with several lines
- **WHEN** la persona o el agente escribe un mensaje de tres renglones
- **THEN** el otro lo recibe con sus tres renglones

#### Scenario: Agent that does not stop writing
- **WHEN** un agente escribe más de 60 mensajes en una hora
- **THEN** el servidor rechaza los siguientes y le dice el motivo

### Requirement: Delivery is visible
Cada mensaje de la persona MUST decir si ya fue enviado, si el agente lo recibió y si lo contestó. SHALL NOT decir que lo recibió antes de que se le haya mostrado al agente.

#### Scenario: Not received yet
- **WHEN** el mensaje se guardó y el agente no lo vio
- **THEN** el chat dice «Enviado»

#### Scenario: Received
- **WHEN** `coord` se lo mostró al agente
- **THEN** el chat dice «Recibido» con su hora

#### Scenario: Answered
- **WHEN** el agente contesta ese mensaje
- **THEN** el chat dice «Contestado» sin que la persona recargue la página

### Requirement: Assign a task
La persona MUST poder darle una tarea a un agente, con título y detalle opcional. La tarea MUST verse en «Por hacer» desde que se envía, y MUST decir si el agente ya la tomó.

#### Scenario: Task from the phone
- **WHEN** la persona asigna «Corregir el inicio de sesión» desde el celular
- **THEN** figura en el chat y en «Por hacer» de ese agente como «Sin tomar»

#### Scenario: Agent takes it
- **WHEN** el agente reporta esa tarea en marcha
- **THEN** pasa a «En marcha» sin quedar repetida

#### Scenario: Agent cannot do it
- **WHEN** el agente rechaza la tarea con un motivo
- **THEN** la persona ve el motivo en el chat, la tarea sale de «Por hacer» y figura como rechazada

#### Scenario: Report without the task
- **WHEN** el agente manda un reporte que no nombra una tarea sin tomar
- **THEN** la tarea sigue en «Por hacer» como «Sin tomar»

### Requirement: Lifeline
El chat MUST guardar en orden y con su hora los mensajes, las preguntas, las respuestas y su resultado, las tareas que empiezan y terminan, lo que la persona marcó como leído, las notas, los bloqueos y las pruebas cortadas. SHALL NOT borrarse por antigüedad.

#### Scenario: Marked as done
- **WHEN** la persona marca como leída una tarea terminada
- **THEN** sale de lo pendiente y sigue en el chat, con la hora en que terminó y la hora en que la leyó

#### Scenario: Question replaced
- **WHEN** un agente cambia una pregunta que la persona ya había respondido
- **THEN** la pregunta anterior y su respuesta siguen en el historial

#### Scenario: Same report twice
- **WHEN** un agente manda dos veces el mismo reporte
- **THEN** el historial no agrega nada la segunda vez

#### Scenario: Agent removed
- **WHEN** la persona quita un agente
- **THEN** su chat pasa a «Archivados», se puede leer y no admite mensajes nuevos

#### Scenario: Archived agent returns
- **WHEN** una sesión vuelve a tomar ese mismo puesto
- **THEN** el chat sale de «Archivados» y sigue con todo su historial y sus preguntas sin responder

### Requirement: Long history stays usable
El chat MUST abrirse en lo primero sin leer o, si no hay nada sin leer, en lo último, y MUST cargar lo anterior al subir. Tres o más cambios seguidos de tareas o de nota, ya leídos, MUST agruparse. Un mensaje, una pregunta, una tarea asignada o un bloqueo SHALL NOT quedar plegado.

#### Scenario: Many task changes
- **WHEN** la persona vuelve a un chat donde ya leyó ocho tareas terminadas seguidas
- **THEN** el chat las muestra en un grupo que se abre al tocar

#### Scenario: Going back in time
- **WHEN** la persona sube en un chat con miles de hechos
- **THEN** se carga lo anterior por partes sin perder el lugar donde estaba leyendo

### Requirement: Search the past
La persona MUST poder buscar palabras en todos los chats, incluidos los archivados, y abrir el resultado en su lugar del historial.

#### Scenario: Find a finished task
- **WHEN** la persona busca «pagos»
- **THEN** ve lo que contiene esa palabra con su proyecto, agente y fecha, y al tocarlo se abre el chat en ese punto

### Requirement: Agent text is data
Lo que escribe un agente MUST mostrarse como texto, sin ejecutar nada de su contenido. Lo que escribe la persona MUST llegarle al agente identificado como mensaje de la persona, separado de lo que escriben otros agentes.

#### Scenario: Agent imitates the person
- **WHEN** un agente escribe en una tarea o en una nota algo que parece una orden de la persona
- **THEN** los demás agentes lo reciben como información de otro agente
