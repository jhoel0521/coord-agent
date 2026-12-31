# platform-support Specification

## Purpose

Asegura que `coord` se comporte igual en Windows, Mac y Linux, y que diga con claridad lo que un sistema no permite.

## Requirements

### Requirement: Same behavior on every system
Las órdenes, los códigos de salida y las decisiones de `coord` MUST ser los mismos en Windows, Mac y Linux, salvo los límites escritos en los README.

#### Scenario: Same decision on every system
- **WHEN** `coord` recibe en dos sistemas distintos las mismas medidas, el mismo pedido y las mismas respuestas del tablero
- **THEN** hace lo mismo en los dos

### Requirement: Missing abilities are told
Cuando un sistema no permite medir o cerrar algo, `coord` MUST seguir funcionando con lo que tiene, y los README MUST decirlo en una tabla por sistema. SHALL NOT mostrar un valor supuesto.

#### Scenario: No temperature on this system
- **WHEN** el sistema no ofrece la temperatura
- **THEN** el tablero dice que no hay sensor y el turno se decide con el resto

#### Scenario: Detached process on Mac
- **WHEN** en Mac una prueba lanza un proceso que se separa antes de que `coord` lo vea
- **THEN** `coord` cierra los demás, y ese límite está en los README

### Requirement: The test ends with coord
Si `coord` muere, la prueba que lanzó MUST terminar en 5 segundos como máximo. En Mac MUST cumplirse mientras quede vivo uno de los dos procesos de `coord`.

#### Scenario: Killed without warning
- **WHEN** el proceso de `coord` que ve la terminal muere de golpe a mitad de una prueba, en cualquiera de los tres sistemas
- **THEN** la prueba y los procesos que `coord` le conoce terminan en 5 segundos como máximo

#### Scenario: Both processes die on Mac
- **WHEN** en Mac mueren a la vez los dos procesos de `coord`
- **THEN** la prueba puede seguir corriendo, y ese límite está en los README

### Requirement: Mac without a download
Mientras no haya una versión publicada para Mac, el instalador MUST decirlo y SHALL NOT descargar ni cambiar nada.

#### Scenario: Install on Mac
- **WHEN** alguien corre el instalador en Mac
- **THEN** lee que todavía no hay versión para descargar y cómo compilarla
