# Spec Delta

## MODIFIED Requirements

### Requirement: Option or own words
La persona MUST poder responder con una opción, con sus palabras o con las dos cosas, y MUST poder cambiar la respuesta hasta que el agente la aplique. Elegir una opción SHALL NOT enviarla: MUST enviarse con un botón, para poder comentar antes. La opción recomendada MUST ir primera. Si el agente marcó la pregunta como múltiple, la persona MUST poder elegir varias.

#### Scenario: Recommended option with a comment
- **WHEN** la persona elige la opción recomendada, escribe un comentario y envía
- **THEN** el agente recibe la opción en un renglón y el comentario debajo

#### Scenario: Option alone
- **WHEN** la persona elige una opción y envía sin comentar
- **THEN** el agente recibe solo la opción

#### Scenario: Answer with one touch
- **WHEN** la persona toca una opción y todavía no envía
- **THEN** queda elegida, puede cambiarla y el agente no recibió nada

#### Scenario: Several options
- **WHEN** la persona marca dos opciones de una pregunta múltiple y toca «Enviar respuesta»
- **THEN** el agente recibe las dos, una por renglón

#### Scenario: Nothing chosen
- **WHEN** la persona no marcó ninguna opción ni escribió nada
- **THEN** no se puede enviar

#### Scenario: Change several options
- **WHEN** la persona vuelve a una pregunta múltiple respondida que el agente no aplicó
- **THEN** ve marcadas las opciones que eligió y puede cambiarlas

#### Scenario: Change after it was applied
- **WHEN** la persona intenta cambiar una respuesta que el agente ya aplicó
- **THEN** la web le dice que ya se aplicó y no la cambia

### Requirement: Applied decisions are cleaned up
El agente MUST registrar qué hizo con la respuesta, o por qué ya no la necesita, y la persona MUST poder verlo. Una decisión aplicada MUST salir de lo pendiente y MUST quedar en el historial del chat con la pregunta, las opciones, la respuesta y el resultado.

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
- **WHEN** el agente aplicó la respuesta y nadie marcó nada como leído
- **THEN** la decisión no cuenta como pendiente y sigue en el chat

#### Scenario: Weeks later
- **WHEN** la persona busca una pregunta que respondió hace semanas
- **THEN** la encuentra en el chat con su respuesta y lo que hizo el agente
