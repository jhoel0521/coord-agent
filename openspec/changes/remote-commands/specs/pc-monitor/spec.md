# Spec Delta

## MODIFIED Requirements

### Requirement: Only names and use leave the PC
El monitor MUST enviar solo las medidas de la PC, qué sesiones de agentes están abiertas, el resultado de lo que la persona pidió y, de cada programa, su nombre, su grupo, cuántos procesos tiene y su uso de RAM y CPU. SHALL NOT enviar los argumentos, los títulos de ventana, las rutas ni el contenido de ningún archivo. La única excepción es la salida de un comando que la persona corrió. El tablero SHALL NOT poder cerrar programas de la PC, salvo lo que abrió uno de esos comandos.

#### Scenario: Secret in a command
- **WHEN** un programa recibió una clave como argumento
- **THEN** esa clave no sale de la PC

#### Scenario: Commands turned off
- **WHEN** la PC no permite comandos a distancia
- **THEN** el monitor no corre ninguno, aunque el servidor se lo pida
