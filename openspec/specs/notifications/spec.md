# notifications Specification

## Purpose

Avisa a la persona en su celular o su computadora cuando algo la necesita, sin que tenga que dejar el tablero abierto y sin molestarla cuando no está disponible.

## Requirements

### Requirement: The person enables each device
La persona MUST poder activar y desactivar los avisos en cada dispositivo desde el tablero, y MUST poder enviarse uno de prueba.

#### Scenario: Enable on the phone
- **WHEN** la persona activa los avisos en su celular y toca «Probar»
- **THEN** le llega un aviso aunque cierre el tablero

#### Scenario: Device that cannot receive them
- **WHEN** el navegador no admite avisos o la persona los bloqueó
- **THEN** el tablero explica qué tiene que hacer en ese dispositivo

### Requirement: Notify what needs the person
MUST enviarse un aviso por una decisión nueva, una tarjeta importante nueva y una prueba cortada por falta de RAM. Al tocarlo MUST abrirse el lugar correspondiente del tablero.

#### Scenario: New decision
- **WHEN** un agente deja una decisión y la persona está disponible
- **THEN** le llega un aviso con el proyecto y la pregunta, y al tocarlo se abre la bandeja

#### Scenario: Several at once
- **WHEN** llegan cinco decisiones en un mismo reporte
- **THEN** la persona ve un solo aviso que dice cuántas esperan respuesta

### Requirement: Silent while the person is away
En la ventana no disponible y en el modo viaje SHALL NOT enviarse avisos. Al volver, MUST enviarse uno solo con el resumen de lo pendiente.

#### Scenario: Decision at night
- **WHEN** un agente deja una decisión a las 23:15
- **THEN** no llega ningún aviso esa noche, y con el reporte de las 08:00, o el primero que llegue después, llega uno que dice cuántas decisiones esperan
