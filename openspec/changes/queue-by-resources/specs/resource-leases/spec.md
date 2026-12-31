# Spec Delta

## MODIFIED Requirements

### Requirement: No test starts without room
`coord run` MUST reservar RAM y CPU antes de correr el comando, y MUST esperar si no hay cupo. El cupo MUST tener en cuenta lo que la PC tiene libre medido, lo que ya reservaron otras pruebas y un margen para el sistema. MUST correr a la vez todas las pruebas que quepan, sin un número máximo por tamaño, salvo entre versiones anteriores de `coord`, que conservan una sola pesada a la vez. Una prueba es pesada si pide 3 GB o más, o la mitad de los hilos o más.

#### Scenario: Enough room
- **WHEN** un agente pide 4 GB y la PC tiene cupo
- **THEN** el comando empieza y el tablero muestra la reserva en marcha

#### Scenario: Several big tests
- **WHEN** hay 20 GB para reservar, hilos de sobra, y llegan seis pruebas de 3 GB
- **THEN** arrancan con 10 segundos de diferencia como mínimo y las seis quedan corriendo a la vez

#### Scenario: Small test next to others
- **WHEN** una prueba de medio giga está corriendo y llega otra que cabe
- **THEN** la segunda empieza sin esperar a la primera

#### Scenario: Not enough RAM
- **WHEN** un agente pide más RAM de la que queda para reservar
- **THEN** queda en cola y tanto la terminal como el tablero dicen cuánta RAM falta

#### Scenario: Busy CPU
- **WHEN** la CPU está al 90 % o más y llega una prueba chica que cabe
- **THEN** la chica empieza, y las pesadas esperan

#### Scenario: Older versions
- **WHEN** dos versiones anteriores de `coord` piden una prueba pesada cada una
- **THEN** corren de a una

#### Scenario: Impossible request
- **WHEN** un agente pide más RAM de la que la PC podría dar estando vacía
- **THEN** se rechaza en el momento, sin quedar en cola

### Requirement: Fair queue
La cola MUST atender primero las pruebas adelantadas, en el orden en que se adelantaron, después a quien lleva 60 minutos esperando, después a los proyectos que la persona puso en su lista, en ese orden, y al final al resto por orden de llegada. Entre las demás de un proyecto MUST valer el orden de llegada. Una prueba MUST poder empezar antes que otra que está delante solo si cabe sin usar lo que esa pidió. Una prueba en marcha SHALL NOT cortarse para dar paso a otra.

#### Scenario: Project with priority
- **WHEN** esperan pruebas de tres proyectos y llega una del primer proyecto de la lista
- **THEN** es la siguiente en correr cuando hay lugar, si no hay adelantadas ni otra que lleve 60 minutos

#### Scenario: No list
- **WHEN** la persona no ordenó ningún proyecto
- **THEN** la cola va por orden de llegada

#### Scenario: Long wait
- **WHEN** una prueba de un proyecto sin prioridad lleva 60 minutos en la cola y nadie adelantó otra
- **THEN** pasa antes que las de los proyectos con prioridad

#### Scenario: Small test behind a big one
- **WHEN** una prueba grande espera y llega una chica que cabe además de lo que pidió la grande
- **THEN** la chica corre y la grande conserva su lugar

#### Scenario: Small test that would delay the big one
- **WHEN** la prueba chica solo cabría usando RAM que pidió la grande
- **THEN** la chica espera detrás

### Requirement: Only the person sets the order
Solo la persona, con su sesión del tablero, MUST poder cambiar el orden de los proyectos. El cambio MUST valer en todas las PCs y para las pruebas que ya esperan. Un agente MUST poder adelantar solo una prueba de su propio puesto, y SHALL hacerlo únicamente cuando la persona se lo pide.

#### Scenario: Order changes while waiting
- **WHEN** la persona sube un proyecto en la lista y ese proyecto tiene una prueba esperando
- **THEN** la prueba toma su nuevo lugar y el tablero lo muestra

#### Scenario: Agent tries to change it
- **WHEN** un agente intenta cambiar el orden con su credencial
- **THEN** el servidor lo rechaza

#### Scenario: Agent tries to advance a foreign test
- **WHEN** un agente intenta adelantar la prueba de otro puesto
- **THEN** el servidor lo rechaza

## REMOVED Requirements

### Requirement: One heavy test at a time
**Reason**: Dejaba RAM y CPU sin usar; ahora entran todas las que quepan.
**Migration**: Ninguna. Las versiones anteriores de `coord` conservan el límite entre ellas hasta actualizarse.

## ADDED Requirements

### Requirement: Tells what each test used
`coord` MUST recordar, por PC, proyecto y comando, la RAM y el tiempo de cada prueba que terminó bien, y MUST decirle al agente cuánta RAM usó. Con el tablero y con historia MUST decirle también cuánta conviene pedir la próxima vez. SHALL NOT cambiar lo que el agente pide. Una prueba que falló, se cortó o se canceló SHALL NOT cambiar la sugerencia.

#### Scenario: Asked for too much
- **WHEN** una prueba sin historia pidió 5 GB, usó 2 GB como máximo y terminó bien
- **THEN** `coord` dice que la próxima vez puede pedir 3 GB: los 2 GB usados más el 50 %

#### Scenario: Used more than reserved
- **WHEN** una prueba usa más de lo que reservó y a la PC le queda RAM
- **THEN** sigue corriendo, y al terminar `coord` dice que la próxima vez pida más

#### Scenario: Failed at once
- **WHEN** una prueba que suele usar 4 GB falla a los dos segundos
- **THEN** ni la sugerencia ni el tiempo estimado cambian

#### Scenario: More than the PC can give
- **WHEN** lo usado más el margen supera lo máximo que la PC puede dar
- **THEN** la sugerencia es ese máximo

### Requirement: Low disk space
Antes de pedir lugar, `coord run` MUST mirar el espacio libre del disco donde corre. Con menos de 5 GB MUST avisar y seguir. Con menos de 1 GB MUST terminar con 75 sin correr el comando ni quedar en cola.

#### Scenario: Little space
- **WHEN** quedan 4 GB libres
- **THEN** la terminal lo avisa y la prueba sigue su camino normal

#### Scenario: Almost no space
- **WHEN** quedan 500 MB libres
- **THEN** la prueba no corre y la terminal dice cuánto espacio queda

### Requirement: One test can go next
La persona MUST poder adelantar una prueba que espera, desde el tablero o pidiéndoselo al agente. La prueba MUST quedar primera en la cola, el resto MUST conservar su orden y el adelanto MUST valer solo para esa prueba.

#### Scenario: Fifth becomes next
- **WHEN** corren A y B, esperan C, D y la de la persona, y ella la adelanta
- **THEN** A y B siguen corriendo, la suya entra apenas quepa y después van C y D

#### Scenario: Next test of the same project
- **WHEN** la prueba adelantada ya empezó y llega otra del mismo proyecto
- **THEN** esa hace la cola normal

#### Scenario: Two advanced tests
- **WHEN** se adelantan dos pruebas
- **THEN** van en el orden en que se adelantaron, y el tablero dice quién adelantó cada una

#### Scenario: Undo
- **WHEN** la persona devuelve a la fila una prueba adelantada que todavía espera
- **THEN** vuelve al lugar que le toca según las reglas de la cola, y el agente no puede volver a adelantarla

### Requirement: Estimated time
`coord status` y el tablero MUST mostrar cuánto lleva y cuánto le falta a cada prueba en marcha, y el lugar de cada una de las que esperan. Sin historia MUST decir que no hay datos y SHALL NOT inventar un tiempo.

#### Scenario: Known test
- **WHEN** corre una prueba que ya se corrió antes y lleva menos que su tiempo habitual
- **THEN** se ve cuánto le falta

#### Scenario: First time
- **WHEN** corre una prueba sin historia
- **THEN** dice «sin datos todavía»

#### Scenario: Past its usual time
- **WHEN** una prueba ya pasó su tiempo habitual
- **THEN** dice que debería terminar pronto, sin dar un número

#### Scenario: Slower than ever
- **WHEN** una prueba con tres corridas guardadas o más supera la más larga
- **THEN** dice que está tardando más de lo normal
