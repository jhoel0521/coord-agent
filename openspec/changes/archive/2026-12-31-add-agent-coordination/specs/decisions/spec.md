# Spec Delta

## Purpose

Junta en una bandeja todo lo que los agentes necesitan que la persona decida, y lleva cada respuesta de vuelta solo a quien la pidió, sin que las preguntas ya resueltas se acumulen.

## ADDED Requirements

### Requirement: Agents ask in one tray
Un agente MUST poder dejar una pregunta con contexto, un ejemplo, opciones con la recomendada marcada y si es urgente. La bandeja MUST agruparlas por proyecto y mostrar cuántas faltan responder.

#### Scenario: New question
- **WHEN** un agente deja una pregunta
- **THEN** aparece en la bandeja con su proyecto y su sección, y el contador sube en uno

#### Scenario: Same question again
- **WHEN** el agente repite la misma pregunta en su siguiente reporte
- **THEN** la bandeja sigue mostrando una sola y conserva la respuesta si ya la tenía

#### Scenario: Report without the question
- **WHEN** el siguiente reporte del agente no trae una pregunta que ya hizo
- **THEN** la pregunta y su respuesta siguen en la bandeja

### Requirement: An answer belongs to the exact question
Una respuesta MUST valer solo para el texto y las opciones que la persona vio. Si el agente los cambia, el servidor MUST tratarla como una decisión nueva sin respuesta y retirar la anterior.

#### Scenario: Question changes after the answer
- **WHEN** un agente repite la clave de una pregunta respondida con otro texto u otras opciones
- **THEN** la nueva queda sin responder y el agente no recibe la respuesta anterior

#### Scenario: Question changes while answering
- **WHEN** la persona responde una pregunta que el agente cambió un momento antes
- **THEN** el tablero le dice que la pregunta cambió y no guarda la respuesta

### Requirement: Only the person answers
Solo la persona, con su sesión del tablero, MUST poder responder una decisión. El servidor MUST rechazar la respuesta que llegue con una credencial de agente.

#### Scenario: Agent tries to answer
- **WHEN** un agente intenta responder una decisión con su credencial
- **THEN** el servidor lo rechaza y la decisión sigue sin respuesta

### Requirement: Option or own words
La persona MUST poder responder con una opción o con sus palabras, y MUST poder cambiar la respuesta hasta que el agente la aplique.

#### Scenario: Answer with one touch
- **WHEN** la persona toca una opción
- **THEN** la respuesta queda guardada y la decisión pasa a «Respondidas»

#### Scenario: Change after it was applied
- **WHEN** la persona intenta cambiar una respuesta que el agente ya aplicó
- **THEN** el tablero le dice que ya se aplicó y no la cambia

### Requirement: Answers reach only who asked
Cada puesto MUST recibir sus respuestas pendientes de aplicar en cada reporte y cuando las pida, y SHALL NOT recibir las de otro puesto.

#### Scenario: Answer arrives with the report
- **WHEN** la persona respondió una decisión y el agente que la pidió manda su reporte
- **THEN** la respuesta del servidor trae la decisión con lo que la persona contestó

#### Scenario: Another station asks
- **WHEN** otro puesto pide sus respuestas
- **THEN** no recibe esa decisión

### Requirement: Applied decisions are cleaned up
El agente MUST registrar qué hizo con la respuesta, o por qué ya no la necesita, y la persona MUST poder verlo. Una decisión aplicada MUST salir de la bandeja cuando la persona toca «Leído» o a las 24 horas.

#### Scenario: Agent applies an answer
- **WHEN** el agente registra «Queda así: se usa la opción A»
- **THEN** la persona ve ese texto junto a su respuesta, y el agente no vuelve a recibir la decisión

#### Scenario: Answer changed meanwhile
- **WHEN** el agente registra lo que hizo con una respuesta que la persona cambió después de que él la leyó
- **THEN** el servidor lo rechaza y la decisión sigue pendiente de aplicar con la respuesta nueva

#### Scenario: Question no longer needed
- **WHEN** el agente cierra una pregunta sin responder porque ya no hace falta
- **THEN** deja de contar como pendiente y la persona ve el motivo

#### Scenario: Nobody marks it as read
- **WHEN** pasan 24 horas desde que se aplicó
- **THEN** la decisión sale de la bandeja
