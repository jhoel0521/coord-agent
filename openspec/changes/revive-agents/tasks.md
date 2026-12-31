# Tareas

En los grupos 2 y 3, primero una prueba que falle. Las pruebas y compilaciones se corren con `coord run` y `CARGO_BUILD_JOBS=4`, según `AGENTS.md`. Cada agente toca solo los archivos de su grupo. Subir, publicar y desplegar necesita el permiso de la persona.

## 1. Ensayos

Archivos: `design.md` de este cambio, para anotar el resultado. **Ningún otro grupo empieza antes de que 1.1 pase.**

- [ ] 1.1 Con la persona presente, abrir desde un servicio de usuario una terminal con Claude Code en una conversación existente, por el reemplazo de la decisión 4; verificar que el número de proceso es el anotado, que conserva el perfil, la conversación y su identificador, que lee el texto, que sigue abierto al reiniciar el servicio, y qué pasa si pide un permiso o la conversación no existe
- [ ] 1.2 Repetir 1.1 con Antigravity y averiguar cómo se conocen desde dentro su conversación y su proceso; verificar con dos sesiones en la misma carpeta. Si no se puede, sacarla de la tabla y avisarle a la persona

## 2. Servidor

Archivos: `api/database/migrations/`, `api/src/` y `api/tests/`.

- [ ] 2.1 Crear `orders` y las columnas nuevas; verificar que una base de la entrega anterior migra sin perder filas y que `api/tests/base_de_php.rs` pasa con lo agregado
- [ ] 2.2 Guardar `folder`, `revivable`, `can` y `sessions`, y calcular `session_state`; verificar cada fila de la tabla de la decisión 3, que `el_pedido_vacio_no_escribe_datos` sigue pasando y que el tablero no suma una consulta por puesto
- [ ] 2.3 Agregar `revive`, la entrega de `orders[]` y `monitor/orders/{id}`; verificar que dos consultas a la vez no lo reciben dos veces, que otra PC y un agente no lo reciben, y cada motivo de 409
- [ ] 2.4 Agregar la tarea propia que vence pedidos y el aviso por fallo; verificar, sin que llegue ningún pedido al servidor, que a los 2 minutos vence y sale un aviso, y que se detiene al apagar el servidor
- [ ] 2.5 Correr `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` y cada parte con `cargo test --test <parte>`; verificar que pasan

## 3. Programa

Archivos: `cli/src/`.

- [ ] 3.1 Guardar `conversation`, `folder` y `config_dir`, y reconocer el proceso de cada herramienta aprobada en los ensayos; verificar que un archivo de sesión anterior se lee, un `git worktree`, un perfil propio y que las demás herramientas dicen por qué no se pueden revivir
- [ ] 3.2 Informar desde el monitor qué sesiones están abiertas; verificar que cerrar una se ve en 15 segundos o menos, que un número de proceso reutilizado no cuenta y que sin cambios el pedido sigue vacío
- [ ] 3.3 Agregar `coord monitor open` y cumplir pedidos según la decisión 4; verificar cada fila de su tabla de resultados, dos pedidos a la vez, el reinicio del monitor en el medio e identificadores con espacios y símbolos
- [ ] 3.4 Correr `cargo test` y medir el monitor 10 minutos en reposo; verificar que las pruebas pasan y que usa menos de 15 MB de RAM y 0,1 % de CPU

## 4. Web

Archivos: `web/`, salvo `web/public/install.*`, y `DESIGN.md`.

- [ ] 4.1 Dibujar el estado y los pasos de revivir según `DESIGN.md`, a 360 y 1440 px, en claro y oscuro; verificar que cubre cada motivo de la decisión 3 y cada resultado de la 4, y que **la persona los aprueba**
- [ ] 4.2 Mostrar el estado de cada agente en la lista y en el chat, con sus motivos; verificar cada fila de la decisión 3 a 360 y 1440 px
- [ ] 4.3 Agregar «Revivir» y sus pasos, también para un mensaje a un agente cerrado; verificar doble toque, vencido, fallado, sin saber y el pedido fallido en «Para usted»
- [ ] 4.4 Correr `pnpm build` y revisar con las skills `ux-check` e `impeccable`; verificar que no quedan fallos bloqueantes

## 5. Integración

Archivos: `README.md`, `README.es.md`, `AGENTS.md`, `PRODUCT.md`, `skill/coord-agent/SKILL.md` y archivos de versión.

- [ ] 5.1 Explicar en los README y la skill cómo se revive un agente y qué hace al volver; verificar que un agente revivido en un tablero local lee sus mensajes y contesta
- [ ] 5.2 Con permiso, publicar en el orden del plan y activar el monitor en la PC de desarrollo; verificar desde el celular cerrar un agente, escribirle, revivirlo y recibir su respuesta

## Workflow follow-up

- Archivar este cambio después de `rebuild-as-agent-chat` y antes que `remote-commands`.
