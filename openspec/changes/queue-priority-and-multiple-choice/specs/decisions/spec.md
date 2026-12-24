# Spec Delta

## MODIFIED Requirements

### Requirement: Option or own words
La persona MUST poder responder con una opción o con sus palabras, y MUST poder cambiar la respuesta hasta que el agente la aplique. Si el agente marcó la pregunta como múltiple, la persona MUST poder elegir varias opciones y agregar algo con sus palabras.

#### Scenario: Answer with one touch
- **WHEN** la persona toca una opción de una pregunta que no es múltiple
- **THEN** la respuesta queda guardada y la decisión pasa a «Respondidas»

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
- **THEN** el tablero le dice que ya se aplicó y no la cambia

## ADDED Requirements

### Requirement: The agent says when several fit
Un agente MUST poder marcar una pregunta como múltiple. Sin esa marca, MUST admitir una sola opción. Cambiar la marca MUST contar como cambiar la pregunta.

#### Scenario: Old agent
- **WHEN** un agente con una versión anterior deja una pregunta sin la marca
- **THEN** la pregunta admite una sola opción, como hasta ahora
