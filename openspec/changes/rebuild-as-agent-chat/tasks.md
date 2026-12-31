# Tareas

En los grupos 2 y 3, primero una prueba que falle. Las pruebas y compilaciones se corren con `coord run` y `CARGO_BUILD_JOBS=4`, según `AGENTS.md`. Los grupos 1 a 4 van en `main`; el 5, el 6 y las tareas 7.1 a 7.3, en la rama `web-nueva`. Cada agente toca solo los archivos de su grupo. Subir, publicar y desplegar necesita el permiso de la persona.

## 1. Antes de empezar

Archivos: `openspec/`.

- [ ] 1.1 Revisar con la persona las tareas abiertas de `add-agent-coordination`, `queue-priority-and-multiple-choice`, `instant-notices` y `pc-monitor`, y archivarlos en ese orden; verificar que `openspec/specs/` tiene sus capacidades y que cada requisito modificado o quitado por este cambio existe ahí con el mismo título
- [ ] 1.2 Comparar cada requisito modificado con su versión archivada; verificar que no se perdió ningún escenario sin querer y que `openspec validate rebuild-as-agent-chat --strict` pasa

## 2. Servidor

Archivos: `api/database/migrations/`, `api/src/` y `api/tests/`.

- [x] 2.1 Crear la tabla y las columnas de «Base», y anotar lo vigente según la decisión 2; verificar con una base 0.3.0 con preguntas y tarjetas de cada columna que no se pierde ninguna fila, que `event_id`, `last_event_id` y `read_event_id` quedan completos, que `api/tests/base_de_php.rs` pasa con lo agregado y que el programa 0.3.0 abre la base migrada y reporta
- [x] 2.2 Anotar los hechos de reportes, preguntas, respuestas, lecturas y pruebas cortadas; verificar un caso por cada `kind` que nace ahí, que un reporte o una lectura repetidos no agregan nada, que leer el chat no marca tarjetas y que una pregunta reemplazada queda con su respuesta
- [x] 2.3 Archivar puestos y ocultar PCs según la decisión 4; verificar que el chat se conserva, que otra sesión retoma el puesto sin 409 y encuentra sus preguntas, que una PC oculta da 404, y que lo archivado no aparece en tablero, estado, topes, pendientes ni avisos. Adaptar las pruebas de `tablero.rs` y `login.rs` que esperan que la PC se borre al quitar su último puesto
- [x] 2.4 Agregar los mensajes de la persona (`/api/ui/chats/{id}/messages`) y del agente (`/api/v1/messages`), `inbox` e `inbox/seen`, y conservar los renglones de `text` y `reason` en `clean_agent_text.rs`; verificar un mensaje de tres renglones en los dos sentidos, repetidos por `client_id`, puesto ajeno, `reply_to` de otro chat, chat archivado, los mensajes 60 y 61 de una hora, e `inbox` vacío presente. Adaptar las comparaciones exactas de `decisiones.rs`
- [x] 2.5 Agregar tareas asignadas, `cards[].task` y `decline` según la decisión 3; verificar que un reporte de un `coord` 0.3.0 no borra una sin tomar, que `trim_dropped` tampoco, que tomarla no la repite, que rechazarla la quita y cuenta como contestada, y cada 422 de la decisión 3
- [x] 2.6 Agregar `events`, `read`, `chats/archived`, `search` y lo nuevo de `GET /board`, y sumar las rutas a `where_number`; verificar los bordes de `before`, `after` y `around`, más de uno a la vez, los mensajes sin leer de varios chats, que un número inválido da 404, que `sin_una_consulta_por_puesto_ni_por_pc` sigue pasando y, con 200 000 hechos en 100 puestos, que cada ruta responde en menos de 300 ms en la PC de desarrollo y que `inbox` usa su índice. Adaptar `datos_del_tablero`, que compara el JSON entero
- [x] 2.7 Agregar el aviso por mensaje, los mensajes en el resumen y `path` según la decisión 6; verificar cada tipo de aviso, que `url` no cambió, el silencio y su resumen, que un chat a la vista calla solo sus mensajes y que una tarea común terminada no avisa. Adaptar en `avisos.rs` las comparaciones exactas, como `una_decision_nombra_el_proyecto_y_la_pregunta`
- [x] 2.8 Correr `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` y cada parte con `cargo test --test <parte>`; verificar que pasan y que, con 20 esperas y dos navegadores simulados durante 5 minutos, el 95 % de los pedidos responde en menos de 200 ms (medido con los pedidos de 5 minutos en 1, a cinco veces el ritmo: 40 ms)

## 3. Programa y skill

Archivos: `cli/src/` (`main.rs`, `board.rs`, `http.rs`, `wait.rs`) y `skill/coord-agent/SKILL.md`.

- [x] 3.1 Mostrar `inbox` en `start`, `answers` y `report`, conservar sus renglones en `clean()` y confirmarlo después de imprimir; verificar que un corte antes de imprimir no lo confirma, y que una tarjeta de otro agente que imita una orden no sale bajo «Mensajes de la persona»
- [x] 3.2 Agregar `say` y `decline` según la decisión 5; verificar texto por argumento y por entrada estándar, varios renglones, un reintento sin duplicado y un número que no existe
- [x] 3.3 Hacer que `coord wait` siga sin preguntas y termine por un mensaje o una tarea, y que `coord` pida dejarla siempre en Claude Code; verificar contra un servidor falso con y sin `inbox`, las 12 horas con el reloj acortado, el cierre de la sesión y, con un agente real, que retoma en 10 segundos o menos
- [x] 3.4 Actualizar la skill: contestar los mensajes, tomar o rechazar tareas y dejar siempre la espera; verificar, tras compilar `coord` y correr `coord skill install` con una carpeta personal temporal, que un agente real contesta una pregunta y toma una tarea en un tablero local
- [ ] 3.5 Correr `cargo test` en `cli/`; verificar que pasa y que nada nuevo queda sin compilar en Windows y Mac cuando la persona autorice `ci.yml`

## 4. Publicar el servidor y `coord`

Archivos: `api/Cargo.toml`, `cli/Cargo.toml`, sus `Cargo.lock`, `api/Dockerfile`, `web/public/install.sh`, `web/public/install.ps1`, `README.md` y `README.es.md`.

- [x] 4.1 Explicar en los dos README los mensajes, `say` y `decline`, y qué herramientas pueden escuchar; verificar que dicen lo mismo y que no traen datos privados
- [ ] 4.2 Con permiso, lanzar `ci.yml` y publicar servidor y `coord` según «GitHub Actions» de `AGENTS.md`, con una copia aparte de la base; verificar en producción que la web actual abre, que un `coord` 0.3.0 reporta y que un aviso viejo abre su lugar

## 5. Diseño, con sesiones nuevas

Archivos: `web/` (solo borrar), `DESIGN.md`, `.ux/` y `docs/`.

- [x] 5.1 Borrar lo que nombra la decisión 1 y dejar en `.ux/standard/tokens.json` solo los colores y su estado; verificar que `web/src` y `DESIGN.md` no existen, que `web/public/` y las protecciones de `Caddyfile` siguen, y que `node .ux/scripts/tokens.mjs .ux/standard/tokens.json` pasa
- [x] 5.2 Proponer con la skill `impeccable` tres direcciones visuales distintas, con el logo y los colores; verificar que **la persona elige una**
- [x] 5.3 Dibujar en esa dirección «Para usted», un chat, el tablero, una PC y la búsqueda, con el lugar que ocuparán en el chat el estado, «Revivir» y los comandos, sin su detalle. A 360 y 1440 px, en claro y oscuro, con datos inventados; verificar que cubre cada requisito de `web-app` y que **la persona las aprueba**. Sin su aprobación no empieza el grupo 6
- [x] 5.4 Escribir el `DESIGN.md` nuevo y completar los tokens; verificar los contrastes con `node .ux/scripts/tokens.mjs .ux/standard/tokens.json`

## 6. Web, con sesiones nuevas

Archivos: `web/`, salvo `web/public/install.*` y `web/public/icons/`.

- [x] 6.1 Crear el proyecto, las direcciones, la entrada y la aprobación de una PC, y agregar las direcciones a `Caddyfile` y `astro.config.mjs` según la decisión 7; verificar en el contenedor que recargar cada dirección abre, que `/chats/x` y `/nada` dan 404, que `/?tab=decisiones` abre «Para usted» que `/activar?codigo=` aprueba un `coord` 0.3.0 y que siguen las cabeceras de seguridad y el 413
- [x] 6.2 Armar el menú de cada tamaño y la lista de chats; verificar proyectos con varias herramientas y PCs, sin leer, y «atrás» a 360 px
- [x] 6.3 Armar el chat: historial, escribir, asignar tarea, estados de entrega, grupos plegados y borradores; verificar con 5000 hechos, sin red, con doble envío, y que «Enviado» pasa a «Recibido» y «Contestado» sin recargar
- [x] 6.4 Armar las preguntas con opción y comentario, iguales en el chat y en «Para usted»; verificar una opción, varias, solo texto, cambiar la respuesta y que tocar una opción no la envía
- [x] 6.5 Armar «Para usted» en el orden de la decisión 7 y marcar como leído; verificar que dice dónde quedó, que lo abre y que se puede deshacer
- [x] 6.6 Armar el tablero y las PCs, con las pruebas en cola y en marcha de cada una; verificar adelantar, liberar, límites, sin sensor y sin monitor
- [x] 6.7 Armar búsqueda, archivados y ajustes; verificar que un resultado abre el chat en su punto y que «Volver a lo último» funciona
- [ ] 6.8 Cambiar en `sw.js` lo que hace al tocar un aviso; verificar que abre `path`, que sin `path` usa `url`, que reutiliza una ventana abierta y que un dispositivo activado con el `sw.js` anterior sigue recibiendo
- [x] 6.9 Correr `pnpm build` y revisar a 360, 768 y 1440 px, en claro y oscuro, con las skills `ux-check` e `impeccable`; verificar que no quedan fallos bloqueantes y que la lista completa de acciones se puede hacer a 360 y a 1440 px

## 7. Integración

Archivos: `README.md`, `README.es.md`, `AGENTS.md`, `PRODUCT.md`, `docs/` y `docker-compose.yml`.

- [x] 7.1 Probar en local con dos agentes reales de herramientas distintas: escribir, preguntar, asignar, rechazar, responder con comentario, archivar y retomar; verificar que cada paso queda en el chat
- [x] 7.2 Actualizar los README, `AGENTS.md` y `PRODUCT.md`, y crear `docs/board.png`, que los README ya nombran y no existe; verificar que la imagen se ve y que no hay datos privados
- [ ] 7.3 Agregar `COORD_BIND` y `COORD_HOST` a `docker-compose.yml` y levantar la web nueva en la red local según la decisión 8; verificar que sin esas variables atiende solo en la propia PC. Después la persona la usa con un agente de prueba, en su computadora y en su celular, también con el teclado abierto: verificar que **la aprueba**
- [ ] 7.4 Con permiso, unir `web-nueva` a `main` y desplegar; verificar desde el celular, con agentes reales, un mensaje, una respuesta con comentario y un aviso que abre su chat. Si algo de eso falla, volver a desplegar la web anterior

## Workflow follow-up

- Archivar este cambio antes que `revive-agents` y `remote-commands`.
