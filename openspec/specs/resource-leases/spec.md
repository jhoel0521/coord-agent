# resource-leases Specification

## Purpose

Evita que una PC se cuelgue: reparte su RAM y su CPU entre las pruebas de todos los agentes, las pone en cola cuando no caben y devuelve lo reservado pase lo que pase.

## Requirements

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

### Requirement: Always released
La reserva MUST liberarse cuando el comando termina, falla o se interrumpe, y MUST vencer sola a los 90 segundos sin señales. Si `coord` muere, la prueba que lanzó MUST terminar con él, sea cual sea la causa, en Windows y en Linux.

#### Scenario: Failing test
- **WHEN** el comando termina con el código 7
- **THEN** la reserva se libera y `coord` termina con el código 7

#### Scenario: Killed by the harness
- **WHEN** la herramienta del agente mata a `coord` a mitad de una prueba
- **THEN** la prueba y sus procesos terminan, y la reserva se libera en 90 segundos como máximo

#### Scenario: Killed without warning on Linux
- **WHEN** `coord` recibe SIGKILL o el sistema lo mata por falta de memoria a mitad de una prueba
- **THEN** la prueba, sus descendientes y los que se separaron de ella terminan en 5 segundos como máximo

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

### Requirement: Progress of a long test
`coord run` MUST decir en la terminal cada 5 minutos cuánto lleva la prueba y cuántas esperan, y a los 30 minutos MUST pedir que se parta. SHALL NOT cortarla por tiempo.

#### Scenario: Test over 30 minutes
- **WHEN** una prueba lleva 30 minutos
- **THEN** la terminal pide partirla y la prueba sigue corriendo

### Requirement: Detached processes belong to the test
En Windows y en Linux, un proceso que la prueba lanzó MUST contar en su RAM y MUST cerrarse con ella, aunque cambie de sesión o de grupo y aunque termine el proceso intermedio que lo lanzó.

#### Scenario: Orphan while the test runs
- **WHEN** la prueba lanza un proceso separado y el intermedio termina
- **THEN** la RAM informada incluye a ese proceso

#### Scenario: Orphan when the test is cut
- **WHEN** `coord` corta o interrumpe esa prueba
- **THEN** el proceso separado también termina

#### Scenario: Process left behind
- **WHEN** el comando termina y deja un proceso corriendo
- **THEN** `coord` lo cierra y termina con el código del comando

### Requirement: Shared memory counts once
En Linux, la RAM informada de una prueba MUST contar una sola vez la memoria que comparten sus procesos.

#### Scenario: Several processes share memory
- **WHEN** seis procesos de una prueba usan los mismos 100 MB compartidos
- **THEN** la RAM informada sube cerca de 100 MB y no de 600 MB

#### Scenario: Memory that cannot be read in detail
- **WHEN** el sistema no deja leer el detalle de un proceso de la prueba
- **THEN** ese proceso cuenta con su memoria residente completa

### Requirement: Interactive command
En una terminal, el comando MUST poder leer del teclado como si se corriera sin `coord`.

#### Scenario: Test asks something
- **WHEN** el comando espera un texto y la persona lo escribe
- **THEN** el comando lo recibe y sigue

### Requirement: Time to clean up
Al interrumpir a `coord` en Linux, la prueba MUST recibir el aviso una sola vez y tener 5 segundos para terminar; lo que quede después MUST cortarse. Un segundo aviso MUST cortar en el momento. `coord` MUST terminar con 130.

#### Scenario: Ctrl+C with cleanup
- **WHEN** la persona pulsa Ctrl+C y la prueba borra sus archivos temporales al recibirlo
- **THEN** la prueba termina su limpieza, recibió un solo aviso y `coord` termina con 130

#### Scenario: Interrupted by the harness
- **WHEN** la herramienta del agente manda SIGTERM solo a `coord`
- **THEN** la prueba recibe el aviso y puede limpiar

#### Scenario: Test ignores the warning
- **WHEN** la prueba ignora el aviso
- **THEN** se corta a los 5 segundos, o antes si llega un segundo aviso

#### Scenario: PC without memory
- **WHEN** `coord` corta la prueba por falta de RAM
- **THEN** la corta en el momento, sin espera, y termina con 137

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
