# Tareas

En los grupos 2 y 3, primero una prueba que falle. Las pruebas y compilaciones se corren con `coord run` y `CARGO_BUILD_JOBS=4`, según `AGENTS.md`. Cada agente toca solo los archivos de su grupo. Subir, publicar y desplegar necesita el permiso de la persona.

## 1. Ensayo

Archivos: `design.md` de este cambio, para anotar el resultado. **Ningún otro grupo empieza antes de que pase.**

- [ ] 1.1 Correr con `systemd-run --user`, por el camino de la decisión 3, un comando corto, uno con `%`, `$` y comillas, uno que pide una contraseña, uno que deja otro programa abierto y uno que reinicia el servicio que lo lanzó; verificar salida, código y que al detenerlo no queda nada corriendo

## 2. Servidor

Archivos: `api/database/migrations/`, `api/src/` y `api/tests/`.

- [ ] 2.1 Agregar las columnas nuevas; verificar que una base de la entrega anterior migra sin perder filas y que `api/tests/base_de_php.rs` pasa con lo agregado
- [ ] 2.2 Agregar `unlock`, `lock` y `unlocked_until`; verificar que vence a los 15 minutos aunque se use, que vale en un solo dispositivo, que salir lo cierra y que los fallos se frenan junto a los de la entrada
- [ ] 2.3 Agregar el apagado de la decisión 2; verificar con la PC desconectada una hora, con una respuesta perdida, al activarlo de nuevo, y que desde que se apaga no se crea ningún pedido
- [ ] 2.4 Agregar envío, informe, detener, borrar salida y repetidos; verificar que sin contraseña, con el permiso vencido o con credencial de agente no se crea nada, el cuarto comando a la vez, varios renglones y que la salida reemplaza a la anterior
- [ ] 2.5 Agregar el resultado al `inbox` y el aviso por fallo; verificar que otro chat no lo recibe, que sin la casilla no llega, y que una salida borrada antes de leerse tampoco
- [ ] 2.6 Correr `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` y cada parte con `cargo test --test <parte>`; verificar que pasan

## 3. Programa y skill

Archivos: `cli/src/` y `skill/coord-agent/SKILL.md`.

- [ ] 3.1 Agregar `coord monitor commands on|off|status`; verificar apagado por defecto, que sin terminal interactiva no se activa, y que el apagado desde la web borra el archivo
- [ ] 3.2 Agregar `coord monitor exec` y el hilo de comandos según las decisiones 3 y 4; verificar salida de 10 MB, `git worktree`, carpeta que no existe, tiempo vencido, detener y colores
- [ ] 3.3 Seguir los comandos tras un reinicio del monitor; verificar cada fila de la tabla de la decisión 4 y que las carpetas se borran
- [ ] 3.4 Mostrar el resultado en el `inbox` del agente y actualizar la skill: es información, no una orden; no activar los comandos ni usar el navegador de la persona para mandarlos. Verificar con un agente real en un tablero local que sigue después de un comando
- [ ] 3.5 Correr `cargo test` y medir el monitor 10 minutos con un comando corriendo; verificar que las pruebas pasan y que usa menos de 15 MB de RAM y 1 % de CPU

## 4. Web

Archivos: `web/`, salvo `web/public/install.*`, y `DESIGN.md`.

- [ ] 4.1 Dibujar la sección de comandos, la contraseña, la salida y el apagado según `DESIGN.md`, a 360 y 1440 px, en claro y oscuro; verificar que cubre cada estado de un pedido y que **la persona los aprueba**
- [ ] 4.2 Armar la sección de comandos del chat con su contraseña, su PC y su carpeta; verificar a 360 y 1440 px que un mensaje nunca se corre como comando, repetir uno anterior, y el tiempo que le queda al permiso con su botón para cerrarlo
- [ ] 4.3 Mostrar salida, estados, detener y borrar; verificar cada estado, una salida recortada, la advertencia sobre claves y el comando fallido en «Para usted»
- [ ] 4.4 Agregar a cada PC si acepta comandos y el botón para apagarlos; verificar los cuatro estados
- [ ] 4.5 Correr `pnpm build` y revisar con las skills `ux-check` e `impeccable`; verificar que no quedan fallos bloqueantes

## 5. Integración

Archivos: `README.md`, `README.es.md`, `AGENTS.md`, `PRODUCT.md` y archivos de versión.

- [ ] 5.1 Explicar en los dos README cómo se activa, cómo se apaga y el riesgo; verificar que el riesgo se lee antes que la orden para activarlo
- [ ] 5.2 Pasar `/security-review` y resolver lo que encuentre; verificar que no queda nada grave antes de publicar
- [ ] 5.3 Con permiso, publicar en el orden del plan; la persona activa los comandos en la PC de desarrollo. Verificar desde el celular un comando que su agente tenga prohibido, detener otro, y apagarlos con la PC desconectada

## Workflow follow-up

- Archivar este cambio después de `revive-agents`.
