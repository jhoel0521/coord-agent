# report-schedule Specification

## Purpose

Fija cuándo reportan los agentes para que la persona sepa a qué hora mirar, y baja el ritmo cuando no está disponible para no gastar trabajo en reportes que nadie lee.

## Requirements

### Requirement: Reports at exact times
El próximo reporte MUST caer siempre a las :00 o a las :30, en la zona horaria de la persona. Un reporte mandado hasta 2 minutos antes de un horario MUST contar como el de ese horario.

#### Scenario: Next slot
- **WHEN** son las 14:05
- **THEN** el próximo reporte es a las 14:30

#### Scenario: Right on time
- **WHEN** son las 14:30 en punto
- **THEN** el próximo reporte es a las 15:00

#### Scenario: Agent wakes up early
- **WHEN** un agente manda a las 14:29 el reporte de las 14:30
- **THEN** la respuesta le dice que el próximo es a las 15:00, y la cabecera del tablero sigue diciendo 14:30 hasta esa hora

### Requirement: Slower while the person is away
Durante la ventana no disponible, de 22:00 a 08:00 si la persona no la cambia, los reportes MUST ser solo a las :00.

#### Scenario: Before the window
- **WHEN** son las 21:45
- **THEN** el próximo reporte es a las 22:00

#### Scenario: Inside the window
- **WHEN** son las 22:10
- **THEN** el próximo reporte es a las 23:00

#### Scenario: End of the window
- **WHEN** son las 07:20
- **THEN** el próximo reporte es a las 08:00, y el que sigue a las 08:30

### Requirement: The person sets availability
La persona MUST poder cambiar la ventana, activar el modo viaje, que la deja como no disponible hasta que lo apague, y declararse disponible aunque esté dentro de la ventana.

#### Scenario: Travel mode
- **WHEN** la persona activa el modo viaje a las 10:10
- **THEN** el próximo reporte es a las 11:00 y sigue cada hora hasta que lo apague

### Requirement: Agents know whether to wait
Cada respuesta del servidor a un reporte MUST decir la hora del próximo y si la persona está disponible, para que el agente siga con lo que no depende de una respuesta.

#### Scenario: Reporting at night
- **WHEN** un agente reporta a las 23:00
- **THEN** la respuesta dice que la persona no está disponible y que el próximo reporte es a las 00:00
