# Tareas

En los grupos 1 y 2, primero una prueba que falle. Las pruebas detienen solo procesos y contenedores que ellas mismas crean. Publicar necesita el permiso de la persona.

## 1. Servidor

Archivos: `api/database/migrations/`, `api/src/` y `api/tests/`.

- [ ] 1.1 Crear `orders` y `hosts.can`; verificar que una base anterior migra sin perder filas y que `api/tests/base_de_php.rs` pasa con lo agregado
- [ ] 1.2 Recibir `can`, `processes`, `containers` y `docker`, y mostrarlos en `GET /hosts/{id}` según la decisión 5; verificar que un `coord` 0.3.0 informa igual, que una consulta vacía no escribe, los topes, y que un texto con renglones o colores llega limpio
- [ ] 1.3 Agregar los pedidos de la decisión 6; verificar que se entregan una sola vez, los vencimientos, los repetidos por `client_id`, un proceso que no está en lo último informado, y que una credencial de agente o de monitor no crea ninguno
- [ ] 1.4 Correr `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` y cada parte con `cargo test --test <parte>`; verificar que pasan

## 2. Programa y skill

Archivos: `cli/src/monitor.rs`, `cli/src/tasks.rs`, `cli/src/os/`, `cli/src/main.rs`, `cli/tests/monitor.rs` y `skill/coord-agent/SKILL.md`.

- [ ] 2.1 Mandar los procesos de cada programa; verificar que de la carpeta sale solo el último nombre, que no sale ningún argumento y qué marca `stoppable` en un proceso propio, uno de otro usuario, el monitor y el escritorio
- [ ] 2.2 Mandar los contenedores según la decisión 4; verificar con un `docker` falso cada valor de `docker`, y con el real que la RAM coincide con `docker stats`
- [ ] 2.3 Cumplir los pedidos según las decisiones 1 a 3; verificar un proceso que se cierra, uno que ignora el pedido, forzarlo, un número reusado, uno que ya no está, detener una prueba de `coord run` y su reserva, y detener e iniciar un contenedor
- [ ] 2.4 Agregar `coord monitor stop on|off` y mostrarlo en `status`; verificar que viene apagado tras actualizar, que sin terminal interactiva no se activa y que apagado rechaza un pedido
- [ ] 2.5 Decir en la skill que un agente no activa esto ni usa el navegador de la persona para detener programas; verificar que el texto está y que `coord skill install` lo instala
- [ ] 2.6 Correr `cargo test` y medir el monitor 10 minutos con alguien mirando; verificar que las pruebas pasan y que usa menos de 15 MB de RAM y 1 % de CPU

## 3. Web

Archivos: `web/src/`.

- [ ] 3.1 Mostrar los procesos al abrir un programa y los contenedores por proyecto; verificar a 360 y 1440 px, en claro y oscuro, 12 procesos con el mismo nombre, sin Docker y cada motivo de `docker`
- [ ] 3.2 Agregar «Detener», «Forzar» e «Iniciar de nuevo» con su confirmación; verificar cada estado de un pedido, el doble toque, un agente, una prueba, lo que no se puede detener y una PC donde no está activado
- [ ] 3.3 Correr `pnpm build` y `ux-check`; verificar que no quedan fallos bloqueantes

## 4. Integración

Archivos: `README.md`, `README.es.md` y `openspec/changes/revive-agents/`.

- [ ] 4.1 Explicar en los dos README qué se ve, cómo se activa y el riesgo; verificar que dicen lo mismo
- [ ] 4.2 Ajustar `revive-agents` para que amplíe `orders` en vez de crearla; verificar con `openspec validate revive-agents --strict`
- [ ] 4.3 Probar en local, con el monitor real: detener un proceso y un contenedor de prueba desde un ancho de celular; verificar que los demás siguen corriendo
- [ ] 4.4 Con permiso, publicar en el orden del plan; la persona activa detener en su PC y lo prueba desde su celular

## Workflow follow-up

- Archivar después de `pc-monitor` y antes de `revive-agents`.
