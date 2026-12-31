# pc-monitor Specification

## Purpose

Permite que la persona vea desde cualquier lugar cómo está cada PC y qué la ocupa, aunque ningún agente esté trabajando.

## Requirements

### Requirement: The PC reports by itself
Con el monitor activo y la sesión del usuario iniciada, la PC MUST informar cada 5 minutos su RAM, CPU, disco y programas, y la temperatura si hay un sensor confiable, sin que intervenga ningún agente.

#### Scenario: No agent working
- **WHEN** pasan 20 minutos sin ningún agente y la persona abre el tablero
- **THEN** ve datos de hace 6 minutos como máximo

#### Scenario: Network returns
- **WHEN** la PC estuvo sin red y vuelve
- **THEN** informa sola en un minuto como máximo

#### Scenario: PC turned off
- **WHEN** una PC con monitor deja de informar por más de 10 minutos
- **THEN** el tablero dice que el monitor está sin señales y desde qué hora, y no muestra la lista de programas ni el disco

#### Scenario: Monitor down with an agent working
- **WHEN** el monitor no informa hace más de 10 minutos y un agente de esa PC sigue reportando
- **THEN** la lista de programas y el disco no se muestran

### Requirement: Live while someone looks
Mientras la persona mira el detalle de una PC, sus datos MUST actualizarse cada 5 segundos. Al dejar de mirarla, MUST volver al ritmo normal en menos de un minuto.

#### Scenario: Open the PC
- **WHEN** la persona abre el detalle de una PC con el monitor activo
- **THEN** en 15 segundos como máximo ve datos nuevos, que siguen cambiando

### Requirement: Tasks ordered by use
El detalle MUST mostrar la RAM, la CPU, el disco y, si la hay, la temperatura, y los programas que más usan, agrupados en pruebas de `coord`, agentes, programas y sistema, cada uno con su RAM y su CPU. Los procesos de un mismo programa MUST sumarse en una línea. MUST poder ordenarse por RAM o por CPU.

#### Scenario: Program with many processes
- **WHEN** un programa tiene 30 procesos con el mismo ejecutable
- **THEN** aparece una sola línea con el total y cuántos son

#### Scenario: Test in progress
- **WHEN** corre una prueba de `coord`, aunque la haya lanzado un agente
- **THEN** los programas suyos que salen en la lista están en el grupo Pruebas, y su proyecto se ve en la reserva

### Requirement: Only names and use leave the PC
El monitor MUST enviar solo las medidas de la PC y, de cada programa, su nombre, su grupo, cuántos procesos tiene y su uso de RAM y CPU. SHALL NOT enviar los argumentos, los títulos de ventana, las rutas ni el contenido de ningún archivo. El tablero SHALL NOT poder cerrar programas de la PC.

#### Scenario: Secret in a command
- **WHEN** un programa recibió una clave como argumento
- **THEN** esa clave no sale de la PC

### Requirement: The person is in control
El monitor MUST instalarse solo cuando la persona lo pide y lo aprueba, MUST arrancar solo con la sesión del usuario, sin permisos de administrador, y MUST poder quitarse con una orden. Activarlo o quitarlo SHALL NOT cambiar nada para los agentes conectados.

#### Scenario: Install and restart
- **WHEN** la persona lo activa y reinicia la PC
- **THEN** vuelve a informar al iniciar su sesión

#### Scenario: Agents already connected
- **WHEN** la persona activa el monitor en una PC con una herramienta conectada
- **THEN** esa herramienta y `coord` a mano siguen funcionando igual

#### Scenario: Remove
- **WHEN** la persona lo quita
- **THEN** deja de informar, no queda nada instalado en la PC y el tablero lo muestra apagado, o quita la PC si no tenía nada más conectado

#### Scenario: Remove without network
- **WHEN** la persona lo quita y el tablero no responde
- **THEN** la PC queda limpia y la terminal dice que falta revocarlo en el tablero

#### Scenario: Revoked
- **WHEN** la persona revoca su credencial desde el tablero
- **THEN** el monitor deja de informar hasta que lo activen de nuevo

#### Scenario: Activate again
- **WHEN** la persona lo activa después de haberlo revocado
- **THEN** aprueba una credencial nueva y la PC vuelve a informar

#### Scenario: System not supported yet
- **WHEN** la persona intenta activarlo en Windows, en Mac o en un Linux sin servicios de usuario
- **THEN** la terminal dice que no está disponible y no deja nada instalado
