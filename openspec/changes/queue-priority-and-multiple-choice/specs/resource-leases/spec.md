# Spec Delta

## MODIFIED Requirements

### Requirement: Fair queue
La cola MUST atender primero a los proyectos que la persona puso en su lista, en ese orden, y después al resto por orden de llegada. Dentro de un proyecto MUST valer el orden de llegada. Quien lleva 60 minutos esperando MUST pasar adelante de todos. Una prueba MUST poder adelantarse solo si cabe sin usar lo que pidió quien está antes. Una prueba en marcha SHALL NOT cortarse para dar paso a otra.

#### Scenario: Project with priority
- **WHEN** esperan pruebas de tres proyectos y llega una del primer proyecto de la lista
- **THEN** es la siguiente en correr cuando termina la que está en marcha

#### Scenario: No list
- **WHEN** la persona no ordenó ningún proyecto
- **THEN** la cola va por orden de llegada

#### Scenario: Long wait
- **WHEN** una prueba de un proyecto sin prioridad lleva 60 minutos en la cola
- **THEN** pasa antes que las de los proyectos con prioridad

#### Scenario: Small test behind a big one
- **WHEN** una prueba grande espera y llega una chica que cabe además de lo que pidió la grande
- **THEN** la chica corre y la grande conserva su lugar

#### Scenario: Small test that would delay the big one
- **WHEN** la prueba chica solo cabría usando RAM que pidió la grande
- **THEN** la chica espera detrás

## ADDED Requirements

### Requirement: Only the person sets the order
Solo la persona, con su sesión del tablero, MUST poder cambiar el orden de los proyectos. El cambio MUST valer en todas las PCs y para las pruebas que ya esperan.

#### Scenario: Order changes while waiting
- **WHEN** la persona sube un proyecto en la lista y ese proyecto tiene una prueba esperando
- **THEN** la prueba toma su nuevo lugar y el tablero lo muestra

#### Scenario: Agent tries to change it
- **WHEN** un agente intenta cambiar el orden con su credencial
- **THEN** el servidor lo rechaza

### Requirement: Progress of a long test
`coord run` MUST decir en la terminal cada 5 minutos cuánto lleva la prueba y cuántas esperan, y a los 30 minutos MUST pedir que se parta. SHALL NOT cortarla por tiempo.

#### Scenario: Test over 30 minutes
- **WHEN** una prueba lleva 30 minutos
- **THEN** la terminal pide partirla y la prueba sigue corriendo
