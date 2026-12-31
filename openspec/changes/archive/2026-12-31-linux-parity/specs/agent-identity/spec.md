# Spec Delta

## ADDED Requirements

### Requirement: Clock changes do not close a session
Una sesión viva MUST seguir reconocida como viva aunque cambie la hora de la PC.

#### Scenario: Clock corrected after boot
- **WHEN** la PC corrige su hora mientras una sesión tiene su puesto
- **THEN** otra sesión que pide ese puesto recibe que está ocupado

### Requirement: Browser independent of the login
El navegador que abre `coord login` MUST seguir abierto cuando la terminal o la herramienta del agente cierran a `coord`. En una PC Linux sin escritorio, `coord login` SHALL NOT abrir ningún navegador.

#### Scenario: Harness closes the command
- **WHEN** la herramienta del agente termina el grupo de procesos de `coord login`
- **THEN** el navegador sigue abierto

#### Scenario: No desktop
- **WHEN** `coord login` corre por SSH, sin escritorio
- **THEN** muestra el enlace y el código, y no lanza nada más
