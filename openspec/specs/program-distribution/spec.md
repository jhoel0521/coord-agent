# program-distribution Specification

## Purpose

Define cuándo se compila en GitHub, para qué sistemas y cómo se limpia, para que nada corra solo ni se acumule.

## Requirements

### Requirement: Workflows run only on request
Los flujos `comprobaciones`, `binarios` y `servidor` MUST correr únicamente cuando la persona los pide.

#### Scenario: Push to main
- **WHEN** se suben cambios o etiquetas a GitHub
- **THEN** no corre ningún flujo

### Requirement: A release of coord covers Linux and Windows
Una publicación de `coord` MUST probar y compilar Linux y Windows antes de publicar. Mac SHALL NOT publicarse todavía.

#### Scenario: Normal release
- **WHEN** la persona lanza `binarios` sobre la etiqueta de una versión
- **THEN** quedan disponibles el programa de Linux, el de Windows y sus sumas

#### Scenario: A test fails
- **WHEN** fallan las pruebas en Linux o en Windows
- **THEN** no se publica ninguno

#### Scenario: Launched without a version tag
- **WHEN** `binarios` o `servidor` se lanzan desde `main`
- **THEN** fallan sin publicar nada

### Requirement: The person decides what is deleted
Los archivos intermedios que suben los flujos MUST borrarse automáticamente al día siguiente. Una versión publicada MUST borrarse solo después de que la persona vea la lista y la confirme.

#### Scenario: Old versions
- **WHEN** hay más de dos versiones de un programa
- **THEN** se le muestran a la persona las que sobran, y sin su confirmación no se borra ninguna

#### Scenario: Version still in use
- **WHEN** una versión vieja es la que nombra un instalador o el `Dockerfile` de la API
- **THEN** no aparece entre las que sobran

#### Scenario: Boards already installed
- **WHEN** se muestra la lista de las que sobran
- **THEN** dice que no sabe qué versiones usan los tableros ya instalados
