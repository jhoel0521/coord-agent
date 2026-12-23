# Spec Delta

## Purpose

Evita que una PC se cuelgue: reparte su RAM y su CPU entre las pruebas de todos los agentes, las pone en cola cuando no caben y devuelve lo reservado pase lo que pase.

## ADDED Requirements

### Requirement: No test starts without room
`coord run` MUST reservar RAM y CPU antes de correr el comando, y MUST esperar si no hay cupo. El cupo MUST tener en cuenta la RAM libre medida, lo que ya reservaron otras pruebas y un margen para el sistema.

#### Scenario: Enough room
- **WHEN** un agente pide 4 GB y la PC tiene cupo
- **THEN** el comando empieza y el tablero muestra la reserva en marcha

#### Scenario: Not enough RAM
- **WHEN** un agente pide más RAM de la que queda para reservar
- **THEN** queda en cola y tanto la terminal como el tablero dicen cuánta RAM falta

#### Scenario: Impossible request
- **WHEN** un agente pide más RAM de la que la PC podría dar estando vacía
- **THEN** se rechaza en el momento, sin quedar en cola

### Requirement: One heavy test at a time
Una PC MUST correr una sola prueba pesada a la vez. Es pesada la que reserva 3 GB o más, o la mitad o más de los hilos de la CPU. El agente SHALL NOT poder declararla liviana.

#### Scenario: Two heavy tests
- **WHEN** dos agentes piden una prueba pesada en la misma PC al mismo tiempo
- **THEN** una corre y la otra espera hasta que la primera termine

#### Scenario: Different PCs
- **WHEN** dos agentes piden una prueba pesada en PCs distintas
- **THEN** las dos corren

### Requirement: Fair queue
La cola MUST atender por orden de llegada. Una prueba MUST poder adelantarse solo si cabe sin usar lo que pidió quien espera antes.

#### Scenario: Small test behind a big one
- **WHEN** una prueba grande espera y llega una chica que cabe además de lo que pidió la grande
- **THEN** la chica corre y la grande conserva su lugar

#### Scenario: Small test that would delay the big one
- **WHEN** la prueba chica solo cabría usando RAM que pidió la grande
- **THEN** la chica espera detrás

### Requirement: Always released
La reserva MUST liberarse cuando el comando termina, falla o se interrumpe, y MUST vencer sola a los 90 segundos sin señales. Si `coord` muere, la prueba que lanzó MUST terminar con él; en Linux, salvo que lo maten con SIGKILL.

#### Scenario: Failing test
- **WHEN** el comando termina con el código 7
- **THEN** la reserva se libera y `coord` termina con el código 7

#### Scenario: Killed by the harness
- **WHEN** la herramienta del agente mata a `coord` a mitad de una prueba
- **THEN** la prueba y sus procesos terminan, y la reserva se libera en 90 segundos como máximo

#### Scenario: PC hangs
- **WHEN** una PC se cuelga o pierde la red con una prueba en marcha
- **THEN** el tablero deja de contar esa reserva a los 90 segundos

### Requirement: Low memory protection
Con menos de 1 GB de RAM libre en dos lecturas seguidas, `coord` MUST cortar la prueba que más se pasó de su reserva o, si ninguna se pasó, la que más RAM usa, y avisar a la persona. SHALL NOT terminar ningún programa que no haya lanzado.

#### Scenario: Test uses more than it reserved
- **WHEN** una prueba reservó 4 GB, usa 12 GB y la PC queda con menos de 1 GB libre
- **THEN** `coord` la corta, termina con el código 137 y el tablero muestra una alerta con lo reservado y lo usado

#### Scenario: Every test within its reservation
- **WHEN** otro programa deja la PC con menos de 1 GB libre y ninguna prueba se pasó de su reserva
- **THEN** `coord` corta la que más RAM usa y el tablero muestra la alerta

#### Scenario: Another program uses the memory
- **WHEN** la RAM se agota y no hay ninguna prueba lanzada con `coord`
- **THEN** `coord` no termina nada

### Requirement: Honest temperature
El tablero MUST mostrar «sin sensor» cuando la PC no ofrece una lectura confiable, y SHALL NOT mostrar un valor supuesto. Con una lectura igual o mayor que el límite (85 °C si la persona no lo cambia), ninguna prueba nueva MUST empezar.

#### Scenario: PC without a reliable sensor
- **WHEN** la única lectura disponible es un valor fijo o imposible para una CPU en uso
- **THEN** el tablero muestra «sin sensor» y el cupo se decide por RAM y CPU

#### Scenario: Hot PC
- **WHEN** la PC marca 88 °C y su límite es 85 °C
- **THEN** las pruebas nuevas esperan y el motivo dice la temperatura

### Requirement: Works without the server
Si el tablero no responde, `coord run` MUST seguir protegiendo la PC: corre una sola prueba a la vez en esa PC, comprueba la RAM libre y avisa en la terminal que no pudo registrar la reserva.

#### Scenario: Server down
- **WHEN** el servidor no responde y dos agentes de la misma PC corren una prueba
- **THEN** corre una y la otra espera a que termine

#### Scenario: Session without a station
- **WHEN** una sesión sin conectar o que no corrió `coord start` corre una prueba
- **THEN** la prueba corre con esta misma protección y la terminal muestra el comando que falta

### Requirement: Visible use of each PC
El tablero MUST mostrar, por PC, la RAM total, libre y reservada, y por cada prueba lo que reservó, lo que usa, quién la corre y, si espera, su lugar y el motivo.

#### Scenario: Running and waiting
- **WHEN** una PC tiene una prueba en marcha y otra en cola
- **THEN** el tablero muestra lo reservado y lo usado de la primera, y el lugar y el motivo de espera de la segunda
