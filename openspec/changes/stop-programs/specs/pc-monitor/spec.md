# Spec Delta

## MODIFIED Requirements

### Requirement: Only names and use leave the PC
El monitor MUST enviar solo las medidas de la PC; de cada programa y proceso, su nombre, su grupo, su número, desde cuándo corre, su uso de RAM y CPU y, si es de la persona, el nombre de la última carpeta donde trabaja; y de cada contenedor, su nombre, su imagen, su proyecto, su estado y su uso. SHALL NOT enviar los argumentos, las variables de entorno, los títulos de ventana, las rutas ni el contenido de ningún archivo. El tablero SHALL NOT poder cerrar programas de la PC, salvo lo que la persona active y pida según `remote-stop`.

#### Scenario: Secret in a command
- **WHEN** un programa o un contenedor recibió una clave como argumento o como variable
- **THEN** esa clave no sale de la PC

#### Scenario: Folder name
- **WHEN** un proceso de la persona trabaja en `/carpeta/privada/demo-app`
- **THEN** de su carpeta solo sale `demo-app`

## ADDED Requirements

### Requirement: Processes of a program
Al abrir un programa en el detalle de una PC, la web MUST mostrar sus procesos que más usan, hasta 20, con su RAM, su CPU, desde cuándo corren y su carpeta, y decir cuántos no se muestran.

#### Scenario: Many with the same name
- **WHEN** la persona abre `node`, que tiene 12 procesos en tres proyectos
- **THEN** distingue de qué proyecto es cada uno

### Requirement: Docker containers
El detalle de una PC MUST mostrar los contenedores que corren, agrupados por proyecto, con su RAM y su CPU. Si no se pueden leer, MUST decir por qué y el resto del monitor MUST seguir igual.

#### Scenario: No Docker
- **WHEN** la PC no tiene Docker
- **THEN** la parte de contenedores no aparece

#### Scenario: Docker does not answer
- **WHEN** Docker está apagado, no contesta o el usuario no tiene permiso
- **THEN** la web dice cuál de los tres es, y la RAM, la CPU y los programas se siguen actualizando
