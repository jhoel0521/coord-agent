# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
