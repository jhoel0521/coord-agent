# Spec Delta

## MODIFIED Requirements

### Requirement: Late agents are visible
El tablero MUST marcar como atrasado al agente trabajando, esperando o bloqueado (`working`, `waiting` o `blocked`) que no reportó 6 minutos después de su horario, y MUST decir cuándo reportó por última vez.

#### Scenario: Missed report
- **WHEN** son las 15:07 y el último reporte de un agente en marcha fue a las 14:01
- **THEN** el tablero lo muestra como atrasado desde las 14:01

#### Scenario: Not late yet
- **WHEN** son las 14:36 y el último reporte de un agente en marcha fue a las 14:01
- **THEN** el tablero no lo marca como atrasado

#### Scenario: Agent with nothing to do
- **WHEN** un agente que reportó que terminó o que no tiene tareas (`done` o `idle`) no vuelve a reportar
- **THEN** el tablero no lo marca como atrasado

## ADDED Requirements

### Requirement: Shows who is listening
El tablero MUST decir en cada agente si recibe las respuestas al momento. SHALL NOT decirlo si pasaron más de 15 segundos desde su última señal de escucha.

#### Scenario: Agent listening
- **WHEN** un agente está escuchando
- **THEN** el tablero dice «Recibe respuestas al momento»

#### Scenario: Agent stops listening
- **WHEN** un agente deja de escuchar
- **THEN** en 20 segundos como máximo el tablero dice que verá la respuesta en su próximo reporte o cuando la persona le escriba
