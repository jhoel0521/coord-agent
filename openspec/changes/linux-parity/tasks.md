# Tareas

Un solo agente, en este orden. En cada punto: primero la prueba, verla fallar con el código de hoy, corregir y verla pasar. Si no falla, se anota y no se corrige.

La persona autorizó compilar y probar en esta PC sin esperar a otras pruebas (2026-12-30).

## 1. Preparación

- [x] 1.1 Contenedor de pruebas fuera del repositorio, con Rust 1.99, Node, Python y `CARGO_BUILD_JOBS=4`; verificar que `cargo test` en `cli/` pasa con el código de hoy y que no se crea `~/.coord`

## 2. Procesos separados (punto 2)

- [x] 2.1 Pruebas con un proceso en otra sesión, cuyo intermedio terminó, que usa 100 MB; verificar que hoy fallan por la RAM informada, al interrumpir y al terminar la prueba
- [x] 2.2 `coord` adopta a los huérfanos, los mide, los recoge y los cierra en vueltas; verificar que pasan las de 2.1 y que un comando que termina con 7 sigue devolviendo 7

## 3. Muerte de `coord` (punto 1)

- [x] 3.1 Quitar de `killing_coord_kills_everything` la excepción de Linux y agregar los casos de `kill -9` al grupo y al trabajador; verificar que el primero falla hoy
- [x] 3.2 Separar el `coord` de afuera y el trabajador; verificar que pasan las de 3.1, que nada queda vivo a los 5 segundos, que otra prueba toma el candado y que el tablero falso recibe el fin de la reserva
- [x] 3.3 Quitar el límite de `kill -9` y anotar el que queda en los dos README; verificar que dicen lo mismo

## 4. Teclado y Ctrl+C (punto 4)

- [x] 4.1 Pruebas en una terminal simulada: leer una línea, Ctrl+C con limpieza que cuenta los avisos, segundo Ctrl+C, prueba que lo ignora, SIGTERM solo a `coord`, Ctrl+Z y `nohup`; verificar cuáles fallan hoy
- [x] 4.2 Prueba en el grupo de la terminal y aviso único con 5 segundos de espera; verificar que pasan las de 4.1, que el código es 130 y que el corte por RAM sigue inmediato con 137

## 5. RAM compartida (punto 3)

- [x] 5.1 Prueba con seis procesos sobre los mismos 100 MB; verificar que hoy informa cerca de 600 MB
- [x] 5.2 Sumar la memoria proporcional, con la residente como respaldo; verificar que informa entre 90 y 200 MB, que el respaldo funciona y cuánto tarda cada lectura

## 6. Revisión del resto

- [x] 6.1 Sesión viva con la hora de la PC cambiada; verificar la sospecha en el código de `sysinfo` y con una prueba, y que otra sesión recibe «ocupado»
  - Confirmado en el código de `sysinfo`, que suma la hora del reloj. No se cambió la hora de esta PC: la prueba comprueba que el dato nuevo no la usa.
- [x] 6.2 Login con un `xdg-open` falso, con y sin escritorio; verificar que el navegador sobrevive al grupo de `coord` y que sin escritorio no se lanza
- [x] 6.3 Temperatura con `Tctl` y `Tdie`, solo `Tctl`, Intel y sin sensor; verificar con pruebas y comparar con `/sys/class/hwmon` en esta PC
- [x] 6.4 Instalador en un contenedor Ubuntu 26.04 con `HOME` temporal: instalación, reinstalación con `coord` en uso, suma incorrecta, descarga cortada y ARM simulado; verificar que nunca queda un `coord` a medias
- [x] 6.5 Skill: cierre de lo que queda corriendo y los 5 segundos; verificar que cada comando que nombra existe en `coord --help` y que `coord skill install` la copia bien con enlaces en `~/.claude/skills`

## 7. Cierre

- [x] 7.1 `cargo test` completo en `cli/` tres veces seguidas y compilación con Rust 1.97.1; verificar que no hay fallos intermitentes
- [x] 7.2 Revisar que el código y las pruebas compilan para Windows; verificar con `cargo check --tests` y que la parte de Windows de `job.rs` no cambió
- [x] 7.3 Binario estático en esta PC, con `HOME` temporal y tablero falso; verificar los puntos 1 a 4 fuera del contenedor y que `~/.coord` sigue sin existir
- [ ] 7.4 Pruebas de Windows en GitHub Actions, solo cuando la persona autorice el push; verificar que pasan
