# Tareas

En los puntos 2 y 3, primero una prueba que falle.

## 1. Ensayo con Claude Code

Archivos: solo `design.md`, para anotar el resultado.

- [ ] 1.1 Dejar en segundo plano un programa que termina a los 75 minutos, con el agente detenido; verificar que la sesión retoma sola y sin pedir permiso. Repetir con una espera de una noche y con esperas cortas: sesión ocupada, cerrada y retomada. Anotar versión, sistema, si `CLAUDE_PID` está presente, si cambia el identificador de la sesión y el resultado en cada forma de Claude Code que use la persona (terminal y control remoto). Si falla en la terminal, siguen solo las partes de la decisión 3

## 2. Servidor

Archivos: `api/src/coord/{clock,stations}.rs`, `api/src/app.rs`, `api/src/http/handlers/agent/decision.rs`, `api/src/http/handlers/human/board.rs`, `api/tests/{decisiones,reporte,tablero,ajustes}.rs`.

- [x] 2.1 Agregar `listening` y `pending` a `/answers`; verificar que sin `listening` todo sigue igual, el conteo con una pregunta sin responder, una respondida, una aplicada y una cerrada, que `listening` no toca `seen_at` y que un puesto ajeno no recibe nada
- [x] 2.2 Mostrar en el tablero quién escucha; verificar que aparece con la primera consulta y se apaga a los 16 segundos
- [ ] 2.3 Si 1.1 pasó, dejar el horario solo en las :00; verificar 14:05 → 15:00, 15:00 → 16:00, 14:59 → 16:00, y atrasado a las 15:07 pero no a las 15:05 con un reporte de las 14:01. Adaptar `el_reporte_de_las_14_29_cuenta_como_el_de_las_14_30`
- [x] 2.4 Medir 50 esperas a la vez durante un minuto; verificar que el tablero responde en menos de 300 ms

## 3. Programa y skill

Archivos: `cli/src/{main,board,config,identity,wait}.rs`, `cli/tests/wait.rs`, `skill/coord-agent/SKILL.md`, `web/public/install.ps1`.

- [x] 3.1 Hacer que `start`, `report`, `ask` y `answers` pidan dejar la espera solo en Claude Code, con preguntas sin aplicar y sin otra viva; verificar los cuatro casos
- [x] 3.2 Escribir `coord wait`; verificar cada fila de la tabla del diseño, una respuesta cambiada, que después de avisar `coord applied` por la respuesta vieja recibe 409 y que una respuesta ya mostrada por `coord report` no lo despierta
- [x] 3.3 Corregir los textos de `coord`: el horario, y en `coord ask` cuándo llegará la respuesta: «al momento» con una espera viva, el pedido de 3.1 en Claude Code sin espera, y «en su próximo reporte o cuando la persona le escriba» en otra herramienta; verificar que no queda «30 minutos» referido a los reportes
- [ ] 3.4 Actualizar la skill con las reglas de las decisiones 2 y 3 y las horas en punto; verificar con el tablero local que un agente detenido sigue en 10 segundos o menos tras responderle, que aplica dos respuestas seguidas y que uno bloqueado deja una pregunta

- [ ] 3.5 Hacer que `install.ps1` le cambie el nombre al programa en uso; verificar en Windows con una espera viva

## 4. Web y documentación

Archivos: `web/src/app/{Agent,Settings}.tsx`, `web/src/lib/{types,demo}.ts`, `README.md`, `README.es.md`, `PRODUCT.md`.

- [ ] 4.1 Mostrar en cada agente «Recibe respuestas al momento» o «Verá la respuesta en su próximo reporte o cuando usted le escriba», y corregir los textos del horario en Ajustes; verificar a 360 y 1440 px
- [ ] 4.2 Corregir en los dos README el horario y cómo llegan las respuestas, y decir que al momento es solo en Claude Code; verificar que dicen lo mismo

## 5. Cierre

- [x] 5.1 Correr las comprobaciones de `AGENTS.md` y el `coord` publicado contra el servidor nuevo; verificar que empieza, reporta, pregunta y aplica una respuesta
- [x] 5.2 Con permiso, subir los números de versión y la versión fija de `api/Dockerfile`, y publicar el servidor y `coord`; verificar que se descargan
- [ ] 5.3 Con permiso, publicar la web; verificar que el próximo reporte cae en punto y en producción que una respuesta desde el celular hace seguir a un agente detenido
- [x] 5.4 Archivar antes `add-agent-coordination` y después este; verificar con `openspec validate`

## Cierre del 2026-12-31

La persona pidió archivar. El código está publicado en la 0.4.0. Las casillas sin marcar no se comprobaron: 1.1, 2.3, 3.4, 3.5, 4.1, 4.2, 5.3.
