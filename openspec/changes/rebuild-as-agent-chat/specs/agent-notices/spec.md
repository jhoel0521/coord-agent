# Spec Delta

## MODIFIED Requirements

### Requirement: Listening costs nothing
Mientras escucha, el agente SHALL NOT gastar turnos ni escribirle a la persona. MUST escuchar mientras su sesión esté abierta, tenga o no preguntas sin aplicar, con una sola espera por sesión, que MUST terminar cuando esa sesión se cierra.

#### Scenario: Quiet hour
- **WHEN** pasa una hora sin respuestas ni mensajes
- **THEN** el agente no hizo nada más que su reporte de la hora

#### Scenario: Session closed
- **WHEN** la persona cierra la sesión de un agente que escucha
- **THEN** la espera termina y la web deja de decir que escucha

#### Scenario: No questions pending
- **WHEN** el agente no tiene preguntas sin aplicar
- **THEN** sigue escuchando, y un mensaje de la persona lo hace seguir

#### Scenario: Older server
- **WHEN** el servidor es anterior y no tiene mensajes
- **THEN** la espera funciona como antes, solo con preguntas

## ADDED Requirements

### Requirement: Messages arrive like answers
Un agente que escucha MUST enterarse de un mensaje o una tarea en 10 segundos como máximo. En las herramientas que no pueden escuchar, MUST llegarle con su próximo reporte o la próxima orden de `coord`, y el chat MUST decirlo.

#### Scenario: Stopped agent in Claude Code
- **WHEN** la persona le escribe a un agente de Claude Code detenido y escuchando
- **THEN** el agente retoma, lee el mensaje y contesta en el chat

#### Scenario: Tool that cannot listen
- **WHEN** la persona le escribe a un agente de otra herramienta
- **THEN** el chat dice que lo leerá en su próximo reporte

#### Scenario: Twelve hours without news
- **WHEN** la espera cumple 12 horas
- **THEN** termina y `coord` le pide al agente que la deje otra vez
