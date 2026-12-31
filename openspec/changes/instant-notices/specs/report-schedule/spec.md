# Spec Delta

## MODIFIED Requirements

### Requirement: Reports at exact times
El próximo reporte programado MUST caer siempre a las :00, en la zona horaria de la persona, esté o no disponible. Un reporte mandado hasta 2 minutos antes de un horario MUST contar como el de ese horario.

#### Scenario: Next slot
- **WHEN** son las 14:05
- **THEN** el próximo reporte es a las 15:00

#### Scenario: Right on time
- **WHEN** son las 15:00 en punto
- **THEN** el próximo reporte es a las 16:00

#### Scenario: Agent wakes up early
- **WHEN** un agente manda a las 14:59 el reporte de las 15:00
- **THEN** la respuesta le dice que el próximo es a las 16:00, y la cabecera del tablero sigue diciendo 15:00 hasta esa hora

## REMOVED Requirements

### Requirement: Slower while the person is away
**Reason**: El reporte ya es cada hora, de día y de noche.
**Migration**: Ninguna. La ventana y el modo viaje siguen decidiendo si suenan los avisos. Si la ventana termina a las 08:30, el resumen puede llegar con el horario siguiente, a las 09:00.
