# Tareas

Un solo agente, en este orden. Lo que toca GitHub espera el permiso de la persona.

## 1. Apagar los flujos

Archivos: `.github/workflows/{ci,release,release-api}.yml`, `AGENTS.md`, `api/Dockerfile` (solo un comentario).

- [x] 1.1 Dejar los tres flujos solo con `workflow_dispatch` y sus archivos intermedios en un día; verificar con `actionlint`, que `on:` tenga solo `workflow_dispatch` y que cada archivo subido tenga `retention-days: 1`
- [x] 1.2 Agregar a `binarios` las pruebas de Linux y Windows antes de compilar; verificar en el archivo que `publish` depende de ellas, que Linux prueba con `musl` y que los controles de versión siguen, también en `release-api.yml`
- [x] 1.3 Escribir en `AGENTS.md` cómo comprobar, publicar (etiqueta, flujo, web) y limpiar; verificar que nombra los tres flujos y la regla de qué versiones quedan
- [x] 1.4 Con permiso, subir `linux-parity` y este grupo juntos y lanzar `comprobaciones`; verificar que no corrió nada solo y que Linux y Windows pasan. Cierra la tarea 7.4 de `linux-parity`

## 2. Separar las reglas

Archivos: `cli/src/`, `cli/tests/`.

- [x] 2.1 Mover a `os/` la parte de cada sistema de los siete archivos del diseño; verificar que pasan todas las pruebas de Linux y que `cargo check --tests` pasa para Windows
- [x] 2.2 Mover la espera a `core/wait.rs`; verificar con datos, sin lanzar procesos: turno dado, tres latidos fallidos, los mismos con el turno ya dado, rechazos 401, 404 y 409, espera sin tablero, reserva liberada, tiempo vencido e interrupción
- [x] 2.3 Mover la prueba en marcha a `core/watch.rs`; verificar con datos: aviso cada 5 minutos, corte por el tablero, corte sin tablero, reserva liberada en marcha y una respuesta buena que anula el corte
- [x] 2.4 Agregar la prueba que revisa `core/`; verificar que falla al escribir ahí `std::fs` y después `target_os`, y que pasa al quitarlos

## 3. Mac

Archivos: `cli/src/os/{mod,unix,macos}.rs`, `cli/tests/run.rs`, `cli/tests/run/{unix,macos}.rs`, `.github/workflows/ci.yml`, `web/public/install.sh`, `README.md`, `README.es.md`.

- [x] 3.1 Sumar Mac a `comprobaciones` y ver si se puede compilar para Mac en el contenedor; verificar con `actionlint` y anotar aquí el resultado: en el contenedor se revisa con `cargo check`, sin armar el programa ni correr sus pruebas
- [x] 3.2 Escribir medidas, navegador, inicio de proceso, los dos procesos, el cierre y las señales; verificar que compila para Mac
- [x] 3.3 Escribir las pruebas de Mac: muerte de cada uno de los dos por separado, Ctrl+C, SIGTERM, segundo aviso, SIGHUP, `nohup`, el corte a los 5 segundos y la temperatura vacía; verificar que compilan
- [ ] 3.4 Hacer que `killing_coord_kills_everything` exija 5 segundos, con procesos que duran 60; verificar que corre en los tres sistemas y que el huérfano inmediato no se exige en Mac
- [x] 3.5 Con permiso, subir y lanzar `comprobaciones`; verificar que Mac pasa. Si falla, se corrige antes del cierre
- [x] 3.6 Mostrar en `install.sh`, al correr en Mac: «Todavía no hay una versión de coord para Mac. Puede compilarla con Rust; vea el README.»; verificar con un `uname` falso que sale con error y no descarga nada
- [x] 3.7 Agregar a los dos README la tabla por sistema: descarga, temperatura, memoria compartida, tiempo para limpiar, límites de cierre y «sin probar» en Mac; verificar que dicen lo mismo

## 4. Cierre

- [x] 4.1 Correr las pruebas de `cli/` tres veces en el contenedor y el control de Windows; verificar que las tres corridas pasan completas y que el control de Windows pasa
- [x] 4.2 Con permiso, lanzar `comprobaciones`; verificar que pasan Linux, Windows y Mac
- [ ] 4.3 Mostrar a la persona la lista de versiones y archivos intermedios que sobran, con el aviso del diseño, y borrar solo lo que confirme; verificar que los dos instaladores y `api/Dockerfile` siguen descargando

## Cierre del 2026-12-31

La persona pidió archivar. El código está publicado en la 0.4.0. Las casillas sin marcar no se comprobaron: 3.4, 4.3.
