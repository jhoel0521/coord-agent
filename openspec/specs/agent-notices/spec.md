# agent-notices Specification

## Purpose

Hace que un agente se entere en segundos de lo que respondió la persona y siga trabajando, sin gastar mientras espera.

## Requirements

### Requirement: Answers arrive at once
Un agente que escucha MUST enterarse de una respuesta nueva o cambiada en 10 segundos como máximo desde que la persona la envía, con el tablero accesible. Enterarse SHALL NOT darla por vista ni por aplicada. La misma respuesta SHALL NOT despertarlo dos veces, y SHALL NOT recibir la de otro puesto.

#### Scenario: Person answers
- **WHEN** la persona responde una pregunta y el agente está escuchando
- **THEN** el agente la recibe en 10 segundos como máximo y sigue con su trabajo

#### Scenario: Answered before listening
- **WHEN** la respuesta llegó cuando el agente todavía no escuchaba y no la había visto
- **THEN** la recibe apenas empieza a escuchar

#### Scenario: Answer already shown
- **WHEN** el agente ya vio la respuesta en un reporte y todavía no la aplicó
- **THEN** escuchar no lo despierta por ella

#### Scenario: Answer changes
- **WHEN** la persona cambia una respuesta que el agente ya vio y no aplicó
- **THEN** el agente recibe la nueva, y el tablero no acepta como aplicada la anterior

#### Scenario: Server restarts
- **WHEN** el tablero se reinicia o se corta la red mientras un agente escucha
- **THEN** el agente vuelve a conectarse solo y no pierde ninguna respuesta

### Requirement: Listening costs nothing
Mientras escucha, el agente SHALL NOT gastar turnos ni escribirle a la persona. MUST empezar a escuchar solo si tiene preguntas sin aplicar, con una sola espera por sesión, que MUST terminar cuando esa sesión se cierra.

#### Scenario: Quiet hour
- **WHEN** pasa una hora sin respuestas
- **THEN** el agente no hizo nada más que su reporte de la hora

#### Scenario: Session closed
- **WHEN** la persona cierra la sesión de un agente que escucha
- **THEN** la espera termina y el tablero deja de decir que escucha

#### Scenario: Nothing to wait for
- **WHEN** el agente intenta escuchar sin preguntas sin aplicar
- **THEN** `coord` lo dice y termina en el momento

### Requirement: Claude Code continues by itself
En Claude Code, una respuesta MUST hacer seguir a un agente detenido sin que la persona le escriba. En las demás herramientas el agente la recibe en su próximo reporte o cuando la persona le escriba, y `coord` y el tablero MUST decirlo.

#### Scenario: Stopped agent in Claude Code
- **WHEN** la persona responde a un agente de Claude Code que está detenido y escuchando
- **THEN** el agente retoma el trabajo sin que ella le escriba

#### Scenario: Another tool
- **WHEN** el agente usa otra herramienta
- **THEN** el tablero dice que verá la respuesta en su próximo reporte o cuando la persona le escriba, y `coord wait` se lo dice y termina

### Requirement: A blocked agent asks
Un agente que no puede seguir sin la persona MUST dejar una pregunta con lo que necesita, además de reportarse bloqueado.

#### Scenario: Blocked while the person is available
- **WHEN** un agente queda bloqueado por algo que solo la persona puede decidir
- **THEN** le llega el aviso de la pregunta en el momento y puede responderla

#### Scenario: Blocked at night
- **WHEN** eso pasa dentro de la ventana de silencio
- **THEN** la pregunta va en el resumen, que puede llegar en el horario siguiente al fin de la ventana
