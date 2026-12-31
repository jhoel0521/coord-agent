# Product

<!-- impeccable:product-schema 1 -->

Salió de `openspec/changes/add-agent-coordination/`, del encargo de marca y de lo que la persona respondió el 2026-12-31 para el rediseño. Lo deducido lleva la marca «(deducido)».

## Platform

web

## Users

Una sola persona que dirige varios agentes de IA en proyectos y PCs distintos. Abre Coord muchas veces al día: en la oficina, desde la computadora; fuera, desde el celular. En los dos hace lo mismo: responder preguntas, dar indicaciones, ver cómo va todo y revisar las PCs. Los agentes no usan la web: reportan con el programa `coord`.

Suele elegir la opción recomendada y siempre quiere agregar su comentario. Escribe con su teclado, a veces con el dictado del propio teclado.

## Product Purpose

Coord reúne en un solo tablero lo que hacen todos los agentes, lleva a la persona lo que necesitan que decida y reparte la RAM y la CPU de cada PC. Cumple su fin cuando la persona no revisa un tablero por proyecto y ninguna PC se cuelga por correr demasiadas pruebas juntas.

## Positioning

Las pruebas piden turno antes de correr, y ese turno se ve en el mismo tablero donde los agentes reportan y preguntan.

## Operating Context

- Los agentes reportan a las :00 y a las :30, y solo a las :00 cuando la persona no está disponible.
- El tablero se actualiza cada 5 segundos.
- Los avisos llegan al celular por una decisión nueva, una tarjeta importante o una prueba cortada por falta de RAM.

## Capabilities and Constraints

- Tarjetas en tres columnas: «En marcha», «Por hacer» y «Terminado».
- Solo la persona responde decisiones, con una opción o con sus palabras.
- En cada PC corren a la vez las pruebas que entran en su RAM y su CPU; las demás esperan y se ve el motivo.
- La persona puede adelantar una prueba que espera, sin cortar a las que corren.
- Todo se puede hacer a 360 px de ancho, sin desplazarse de costado.
- Si una PC no tiene sensor confiable, se muestra «sin sensor», nunca un valor supuesto.
- Hay una sola cuenta humana. No es una herramienta para equipos.

## Decidido para el rediseño

Los chats, los mensajes y las tareas ya están en el código y salen con la próxima versión. Revivir agentes y correr comandos todavía no existen.

- La web se rehace como una bandeja de chats: cada proyecto agrupa a sus agentes, de cualquier herramienta y PC, y cada agente tiene su chat. El tablero y los recursos de las PCs siguen a mano.
- La persona puede escribirle a un agente o darle una tarea cuando quiera, y el agente contesta en el chat. No es ver ni manejar su sesión en vivo.
- Cada agente dice si su sesión está abierta, y la persona puede revivirlo desde la web.
- La persona puede correr cualquier comando en sus PCs desde la web. Viene apagado, se activa en cada PC y pide la contraseña.
- El chat es la línea de vida del agente: guarda mensajes, preguntas, respuestas y tareas terminadas, con su hora.
- Una opción se elige, se puede comentar y después se envía.
- Coord no graba audio ni lo pasa a texto.
- Del diseño anterior se conservan solo el logo y los colores.
- Un mensaje a un agente cerrado espera hasta que vuelva. El historial no se borra por antigüedad.

## Brand Commitments

- Nombre: Coord. El programa se escribe `coord`.
- Voz: español simple, de usted, sin códigos internos.
- Símbolo: enjambre en formación, elegido por la persona. Los archivos están en `brand/`.

## Evidence on Hand

No hay testimonios, cifras de uso ni clientes. No se inventan.

## Product Principles

1. Primero lo que necesita a la persona; después, todo lo demás.
2. Nada desaparece sin dejar rastro: lo resuelto sale de lo pendiente, pero se puede volver a encontrar.
3. Decir siempre el motivo: por qué espera, por qué se cortó, desde cuándo está atrasado.
4. No mostrar datos supuestos.
5. El celular hace todo lo que hace la computadora.
6. Corto primero y detalle al tocar: entenderse de un vistazo antes que verse llamativo.

## Accessibility & Inclusion

- Contraste de 4,5:1 en textos y 3:1 en íconos y bordes, en claro y en oscuro.
- Ningún estado se distingue solo por el color.
