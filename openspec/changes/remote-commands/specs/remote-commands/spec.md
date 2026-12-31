# Spec Delta

## Purpose

Permite que la persona corra desde la web cualquier comando en una de sus PCs, por ejemplo uno que su agente tiene prohibido, y exige pruebas de que es ella quien lo pide.

## ADDED Requirements

### Requirement: Off until enabled on the PC
Los comandos MUST venir apagados. MUST activarse y desactivarse en cada PC desde su propia terminal, y SHALL NOT poder activarse desde la web. La web MUST poder desactivarlos, aunque la PC esté desconectada.

#### Scenario: Not enabled
- **WHEN** la persona intenta correr un comando en una PC que no lo permite
- **THEN** la web dice cómo activarlo en esa PC y no manda nada

#### Scenario: Turned off from the phone
- **WHEN** la persona desactiva los comandos de una PC desde la web
- **THEN** la PC deja de aceptarlos hasta que se activen otra vez en su terminal

#### Scenario: Turned off with the PC disconnected
- **WHEN** la persona los desactiva con la PC apagada y la enciende al día siguiente
- **THEN** no se corre ningún comando en ningún momento, y la PC queda con los comandos apagados

#### Scenario: Command in progress
- **WHEN** la persona los desactiva mientras corre un comando y la PC está conectada
- **THEN** ese comando se detiene en 10 segundos como máximo

### Requirement: Password before commands
Antes de correr comandos, la web MUST pedir de nuevo la contraseña. El permiso MUST vencer a los 15 minutos de escribirla, se use o no, y valer solo en ese dispositivo. La persona MUST poder cerrarlo antes. Los intentos fallidos MUST frenarse igual que en la entrada.

#### Scenario: First command
- **WHEN** la persona va a correr un comando y no tiene un permiso vigente
- **THEN** la web la pide, y sin ella no se corre

#### Scenario: Phone left unlocked
- **WHEN** alguien toma el celular con la sesión abierta y el permiso vencido
- **THEN** no puede correr comandos sin la contraseña

#### Scenario: Using it does not extend it
- **WHEN** se corren comandos sin parar durante 15 minutos
- **THEN** el permiso vence igual y la web pide la contraseña

### Requirement: Only the person orders a command
Un comando MUST salir solo de la sesión de la persona. Una credencial de agente SHALL NOT poder pedirlo, aprobarlo ni activarlo, y el texto de un agente SHALL NOT convertirse en un comando sin que la persona lo envíe.

#### Scenario: Agent credential
- **WHEN** un agente usa su credencial para pedir un comando
- **THEN** el servidor lo rechaza

#### Scenario: Agent suggests a command
- **WHEN** un agente escribe en el chat el comando que necesita
- **THEN** queda como texto, y se corre solo si la persona lo envía ella misma

### Requirement: Commands live in the chat
Cada chat MUST tener una sección para mandar comandos a la PC de ese agente, distinta de la caja de mensajes. MUST mostrar la PC y la carpeta donde va a correr, y la persona SHALL NOT tener que escribir la ruta.

#### Scenario: No path needed
- **WHEN** la persona abre la sección de comandos en el chat de un agente y escribe `gh pr list`
- **THEN** ve antes de enviarlo en qué PC y carpeta corre, y corre ahí sin escribir `cd`

#### Scenario: Message or command
- **WHEN** la persona escribe en la caja de mensajes algo que parece un comando
- **THEN** le llega al agente como mensaje y no se corre

#### Scenario: Run it again
- **WHEN** la persona toca un comando anterior de ese chat
- **THEN** puede repetirlo o cambiarlo antes de enviarlo

### Requirement: Any command, as the person
El comando MUST correr en la PC del agente, en la carpeta donde ese agente trabaja, con el usuario de la persona y los programas que tiene en su terminal. MUST poder correrse aunque el agente esté cerrado. SHALL NOT haber una lista de comandos permitidos.

#### Scenario: Blocked for the agent
- **WHEN** la persona corre `gh pr merge 12` porque su agente lo tiene prohibido
- **THEN** corre en la carpeta de ese agente y el chat muestra la salida y si terminó bien

#### Scenario: Agent in a separate copy
- **WHEN** el agente trabaja en una copia aparte del repositorio
- **THEN** el comando corre en esa copia; si ya no existe, no corre y el chat lo dice

#### Scenario: Command that asks something
- **WHEN** el comando espera que alguien escriba, como una contraseña de administrador
- **THEN** no queda esperando para siempre: falla o vence, y el chat lo dice

### Requirement: Output in the chat
La salida MUST verse mientras el comando corre, con 5 segundos de atraso como máximo, y MUST quedar en el historial con el comando, la hora, cuánto duró y su resultado. Si es más larga que el límite, MUST decir que se recortó.

#### Scenario: Long output
- **WHEN** un comando escribe más de 64 KB
- **THEN** el chat muestra el principio y el final, y dice cuánto se recortó

#### Scenario: Secret in the output
- **WHEN** la salida trae una clave
- **THEN** la persona puede borrar esa salida del historial, y queda anotado que se borró

#### Scenario: Agent already read it
- **WHEN** la persona borra una salida que el agente ya leyó
- **THEN** la web le dice que el agente ya la vio

### Requirement: Stop a command
La persona MUST poder detener un comando que corre. MUST cortarse solo al llegar a su límite de tiempo, de 10 minutos si no eligió otro. SHALL NOT quedar nada suyo corriendo.

#### Scenario: Stop
- **WHEN** la persona toca «Detener»
- **THEN** el comando y lo que haya abierto terminan, y el chat dice «Detenido por usted»

#### Scenario: Coord updates itself
- **WHEN** el comando actualiza `coord` y reinicia el monitor
- **THEN** el comando no se corta y su resultado llega al chat

#### Scenario: Too many at once
- **WHEN** ya corren tres comandos en una PC y la persona manda otro
- **THEN** no corre y la web dice por qué

### Requirement: The agent learns the result
La persona MUST poder elegir si el agente se entera del resultado, y por defecto se entera. El agente MUST recibirlo como información y SHALL NOT recibir salidas de comandos corridos desde otro chat.

#### Scenario: Agent waiting for a command
- **WHEN** termina un comando corrido desde su chat y el agente está escuchando
- **THEN** recibe el comando, el resultado y el final de la salida, y sigue con su trabajo

### Requirement: A failed command reaches the person
Un comando que falla, vence o queda sin noticias MUST aparecer en «Para usted» y MUST enviar un aviso, con las mismas reglas de silencio que los demás.

#### Scenario: Fails while the person is away
- **WHEN** un comando termina con error y la persona no tiene ese chat a la vista
- **THEN** le llega un aviso con el comando y el agente

#### Scenario: Stopped by the person
- **WHEN** la persona detiene un comando
- **THEN** no llega ningún aviso
