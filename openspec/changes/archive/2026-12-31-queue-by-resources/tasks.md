# Tareas

Después de `cli-multiplatform` y `pc-monitor`. El primero fija las rutas finales de `cli/src/`. En los puntos 1 y 2, primero una prueba que falle.

## 1. Servidor

Archivos: `api/database/migrations/`, `api/src/coord/leases.rs`, `api/src/models/`, `api/src/routes/{api,web}.rs`, `api/src/http/handlers/agent/{lease,station}.rs`, `api/src/http/handlers/human/{lease,board}.rs`, `api/src/http/middleware/php.rs`, `api/tests/{reservas,tablero,base_de_php}.rs`.

- [x] 1.1 Crear `test_stats` y las tres columnas de `leases`; verificar que las filas existentes no cambian y que `base_de_php.rs` espera también la tabla y las columnas nuevas
- [x] 1.2 Quitar el límite de pesadas para pedidos con `command_key` y separar 10 segundos sus arranques; verificar que con 20 GB para reservar terminan corriendo a la vez seis de 3 GB, que con la CPU al 95 % entra una chica y no una pesada, y que dos sin `command_key` siguen de a una
- [x] 1.3 Adaptar las pruebas de la regla vieja: `una_pesada_por_pc_y_la_siguiente_empieza_al_terminar` y `veinte_a_la_vez_dejan_una_sola_en_marcha` pasan a cubrir pedidos sin `command_key`; verificar con una nueva que 20 pedidos a la vez de 2 GB y 1 hilo, con `command_key` y más RAM pedida que la que hay, dejan en marcha exactamente los que caben, en 20 repeticiones. Cambiar también las tres que comparan la respuesta exacta de `beat` y `end`
- [x] 1.4 Guardar la historia y calcular la sugerencia; verificar que solo se guardan las que terminan con 0 y con medida, el margen, que 9 GB usados en una PC de 16 no sugieren más de 13, el tope de 10 y la limpieza a los 30 días sin reservas vencidas
- [x] 1.5 Adelantar y deshacer; verificar el orden con dos adelantadas en el mismo segundo, que repetir no cambia nada, que la siguiente del proyecto no hereda el adelanto, que el agente no repite lo que la persona devolvió, que al adelantar se reparte de nuevo y los códigos 403, 404 y 409
- [x] 1.6 Calcular el tiempo estimado; verificar los cuatro valores de `estimate`
- [x] 1.7 Agregar los campos nuevos a `status` y al tablero; verificar las respuestas exactas de `tablero.rs`

## 2. Programa

Archivos: `cli/Cargo.{toml,lock}`, `cli/src/{main,run,lock,board,identity}.rs`, `cli/src/core/`, `cli/src/os/`, `cli/tests/run.rs`.

- [x] 2.1 Dejar de usar `heavy.lock`; verificar que dos pesadas con lugar dado por el tablero corren a la vez
- [x] 2.2 Calcular y mandar `command_key`; verificar que cambia con la carpeta y con los argumentos, y que no cambia entre corridas ni con la raíz en otra ruta ni entre dos *worktrees*
- [x] 2.3 Conservar sin tablero una sola prueba a la vez; verificar que `without_server_runs_one_at_a_time` sigue pasando
- [x] 2.4 Mirar el espacio en disco; verificar con valores dados: 6 GB no dice nada, 4 GB avisa y corre, 0,5 GB no corre y termina con 75, y sin dato corre
- [x] 2.5 Agregar `coord next <número>`, y a `coord status` los tiempos y quién adelantó; verificar los textos del diseño, el número en el mensaje de espera y los errores de prueba ajena, ya empezada e inexistente
- [x] 2.6 Escribir el resumen al terminar; verificar los textos del diseño, el caso sin tablero y el caso sin medida
- [x] 2.7 Con permiso, lanzar `comprobaciones`; verificar que pasan Linux, Windows y Mac

## 3. Web

Archivos: `web/src/app/Hosts.tsx`, `web/src/lib/{api,types,format,demo}.ts`.

- [x] 3.1 Mostrar tiempos y quién adelantó: los cuatro textos del diseño junto a las que corren, «la adelantó usted» y «la adelantó el agente»; verificar cada texto a 360 y 1440 px, en claro y oscuro
- [x] 3.2 Agregar «Poner primera» y «Devolver a la cola» en las que esperan, y corregir los motivos viejos de la demostración; verificar con teclado, con una prueba que empezó mientras tanto y que en la demostración devolver no borra la prueba

## 4. Skill y documentación

Archivos: `skill/coord-agent/SKILL.md`, `README.md`, `README.es.md`, `AGENTS.md`, `PRODUCT.md`.

- [x] 4.1 Explicar en la skill los tiempos de `coord status`, la sugerencia y su límite con Docker, y que `coord next` es solo a pedido de la persona; verificar con dos agentes nuevos: a uno se le pide «corra las pruebas» y no adelanta, y a otro «córralas ya, antes que las demás» y sí
- [x] 4.2 Cambiar en los dos README, `PRODUCT.md` y `AGENTS.md` lo que describe una sola pesada a la vez; verificar que ninguno conserva el límite viejo. En `AGENTS.md`: las pruebas pesadas se corren con `coord run`, que decide cuántas entran

## 5. Cierre

- [x] 5.1 Correr seis pruebas reales a la vez en la PC de desarrollo, con un tablero local y algunas que usen más hilos que los pedidos, y adelantar una séptima; verificar que la RAM libre nunca baja de 1 GB, que ninguna se corta y que la adelantada es la siguiente en entrar
- [x] 5.2 Con permiso, copiar la base y publicar el servidor; verificar que un `coord` anterior corre una prueba
- [x] 5.3 Con permiso, subir los números de versión y publicar `coord`, según `AGENTS.md`; verificar que se descarga
- [ ] 5.4 Con permiso, publicar la web; verificar desde el celular y en producción una prueba adelantada, su tiempo estimado y su resumen
- [x] 5.5 Archivar en este orden: `add-agent-coordination`, `queue-priority-and-multiple-choice`, `linux-parity` y este; verificar con `openspec validate` después de cada uno

## Cierre del 2026-12-31

La persona pidió archivar. El código está publicado en la 0.4.0. Las casillas sin marcar no se comprobaron: 5.4.
