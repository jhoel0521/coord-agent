# agent-identity Specification

## Purpose

Conecta a cada agente con el tablero sin que nadie copie claves, y distingue quién es quién para que los reportes, las respuestas y las reservas de agentes distintos nunca se mezclen.

## Requirements

### Requirement: Terminal login approved by the person
`coord login <dirección>` MUST mostrar un código corto y la dirección donde aprobarlo, y esperar la respuesta. La terminal MUST quedar conectada solo cuando la persona, con su sesión iniciada en el tablero, aprueba ese código.

#### Scenario: Approved login
- **WHEN** un agente corre `coord login` y la persona aprueba el código desde el navegador o el celular
- **THEN** la terminal confirma la conexión sin que nadie haya escrito ni copiado una clave

#### Scenario: Agent runs the login
- **WHEN** un agente corre `coord login` en segundo plano
- **THEN** el enlace y el código están en la salida antes de la aprobación, para que el agente se los pase a la persona

#### Scenario: Rejected login
- **WHEN** la persona rechaza el código
- **THEN** la terminal lo dice, termina con error y no guarda ninguna credencial

#### Scenario: Expired code
- **WHEN** pasan 10 minutos sin respuesta
- **THEN** el código deja de servir y la terminal pide empezar de nuevo

### Requirement: Approval shows who is asking
La pantalla de aprobación MUST mostrar la PC, el sistema, la herramienta y el mismo código que se ve en la terminal, para que la persona los compare antes de aprobar. MUST avisar si la PC es nueva o si otra ya usa ese nombre.

#### Scenario: Comparing before approving
- **WHEN** la persona abre la dirección que mostró la terminal
- **THEN** ve la PC, el sistema, la herramienta y el código, con las opciones de aprobar y rechazar

#### Scenario: Another PC with a known name
- **WHEN** pide conectarse una PC distinta con el nombre de una ya registrada
- **THEN** la pantalla lo advierte y, si la persona aprueba, queda como otra PC, sin acceso a los puestos de la primera

#### Scenario: Visitor without a session
- **WHEN** alguien abre esa dirección sin haber iniciado sesión en el tablero
- **THEN** ve el inicio de sesión y no los datos de quien pide conectarse

### Requirement: Text from agents is data
El sistema MUST quitar los caracteres de control de los textos que mandan los agentes y MUST mostrar los de otros puestos en una sola línea. SHALL NOT existir una forma de que el texto de un agente parezca, para otro, una respuesta de la persona.

#### Scenario: Forged answer
- **WHEN** un agente manda una sección con saltos de línea y un texto que imita una respuesta de la persona
- **THEN** los demás agentes lo ven en una sola línea, dentro del puesto de quien lo mandó, y no reciben ninguna respuesta nueva

### Requirement: One credential per PC and tool
Cada credencial MUST pertenecer a una PC y a una herramienta (Claude Code, Codex, OpenCode, Gemini u otra). La persona MUST poder revocar una sin afectar a las demás, y el servidor SHALL NOT guardar ninguna que se pueda usar si alguien lee la base.

#### Scenario: Revoking one tool
- **WHEN** la persona revoca la credencial de una herramienta en una PC
- **THEN** esa herramienta ya no puede usar el tablero desde esa PC y las demás siguen funcionando

#### Scenario: Leaked database
- **WHEN** alguien lee la base de datos
- **THEN** no encuentra ninguna credencial con la que pueda conectarse

### Requirement: Stations identify the work
Un puesto MUST quedar definido por la PC, la carpeta principal del proyecto y la sección. La herramienta, el proveedor, el modelo, el perfil y la rama MUST mostrarse, pero SHALL NOT definir el puesto.

#### Scenario: Two copies of one project
- **WHEN** dos sesiones trabajan en la sección «backend» de dos copias del mismo proyecto en la misma PC
- **THEN** el tablero muestra dos puestos y cada uno recibe solo sus respuestas

#### Scenario: Worktree of a project
- **WHEN** una sesión trabaja desde un worktree
- **THEN** su puesto es el de la carpeta principal del proyecto y el tablero muestra la rama del worktree

#### Scenario: Another tool takes over
- **WHEN** otra herramienta continúa una sección que dejó Claude Code
- **THEN** conserva el puesto, sus tarjetas y las respuestas que faltaba aplicar

### Requirement: One live session per station
Un puesto MUST admitir una sola sesión viva. Otra sesión MUST ser rechazada mientras la primera siga viva, y MUST poder tomar el puesto cuando la primera ya terminó.

#### Scenario: Busy station
- **WHEN** una sesión pide un puesto que ocupa otra sesión viva
- **THEN** el programa lo rechaza, dice qué sesión lo ocupa y pide elegir otra sección

#### Scenario: Previous session closed
- **WHEN** la sesión anterior del puesto ya se cerró
- **THEN** la nueva toma el puesto con sus tarjetas y las respuestas que faltaba aplicar

#### Scenario: Session restarted in the same process
- **WHEN** la herramienta reinicia la sesión sin cerrarse y su identificador cambia
- **THEN** sigue en su puesto, sus comandos lo reconocen y no se bloquea a sí misma

#### Scenario: Displaced session
- **WHEN** una sesión que perdió su puesto intenta reportar
- **THEN** el servidor la rechaza y no cambia ninguna tarjeta

### Requirement: Commands know their station
Después de `coord start`, los demás comandos de la misma sesión MUST reconocer su puesto sin repetir la PC, la carpeta ni la sección.

#### Scenario: Report after starting
- **WHEN** una sesión que ya corrió `coord start` manda un reporte sin indicar quién es
- **THEN** el reporte queda en su puesto

#### Scenario: Command before starting
- **WHEN** una sesión manda un reporte sin haber corrido `coord start`
- **THEN** el programa no envía nada y muestra el comando que falta

### Requirement: Sub-agents work under their lead
Los subagentes MUST quedar dentro del puesto de su maestro. MUST poder reservar recursos con un nombre propio, y SHALL NOT tener puesto, tarjetas ni decisiones aparte.

#### Scenario: Sub-agent runs a test
- **WHEN** un subagente corre una prueba con el nombre «e2e-login»
- **THEN** la reserva aparece en el puesto de su maestro con ese nombre

#### Scenario: Several sub-agents at once
- **WHEN** tres subagentes del mismo maestro piden correr pruebas a la vez
- **THEN** cada reserva cuenta por separado en el cupo de la PC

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
