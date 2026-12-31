# Diseño

## Context

«Prueba» es el comando que un agente corre con `coord run`. En Linux, `coord` son dos procesos: el de afuera, que ve la terminal, y el trabajador, que lanza la prueba. Si muere uno, el otro cierra todo (ver `linux-parity`). En Windows hay un solo proceso y el sistema cierra la prueba con Job Objects. El «tablero» es el servidor que da el turno.

Las reglas están dentro del ciclo de `cli/src/run.rs`, así que solo se prueban lanzando procesos de verdad. `machine.rs`, `job.rs`, `signals.rs`, `login.rs`, `identity.rs` y `config.rs` tienen partes de cada sistema.

En GitHub, `binarios` y `servidor` sacan la versión del nombre de la etiqueta, y `binarios` no corre las pruebas antes de publicar.

## Goals / Non-Goals

**Goals:** reglas que se prueban sin procesos, reloj ni red; que sumar un sistema no obligue a tocar las reglas; que un error en Mac se note.

**Non-Goals:** cambiar lo que hace `coord` en Linux y Windows; publicar para Mac; ARM en Linux o Windows; separar las herramientas de los agentes en piezas, que se hará cuando haya una segunda; estimaciones, que son de `queue-by-resources`.

## Decisions

### 1. Un centro que solo recibe datos

```
cli/src/
  core/   wait.rs   esperar turno: seguir, correr, rendirse o pasar a trabajar sin tablero
          watch.rs  prueba en marcha: seguir, avisar, cortar o soltar la reserva
          stop.rs   cierre: cuánto se espera y cuándo un segundo aviso es insistencia
  os/     mod.rs  unix.rs  linux.rs  windows.rs  macos.rs
  run.rs  el ciclo: mide, pregunta al tablero, consulta al centro y hace lo que dice
```

- El centro recibe hechos (una medida, una respuesta, un aviso, cuánto tiempo pasó) y devuelve qué hacer. No llama a nada de afuera.
- Dos casos que no son directos: un rechazo del tablero entra como un tipo propio de `core/` (`Reply`), que `run.rs` arma desde el de `http`; y el candado se toma afuera cuando el centro lo pide, y su resultado vuelve como un hecho.
- `os/` ofrece las mismas funciones en cada sistema: `guard`, `Interrupt` (`new`, `requested`), `Tie` (`new`, `spawn`, `used_mb`), `Tree` (`tick`, `stop`, `kill`), `read_temp`, `proportional`, `open_browser`, `exit_code`, `candidates`, `runnable` y lo propio de `identity.rs` y `config.rs`. Se elige al compilar. Donde un sistema no necesita una, no hace nada.
- Lo común de Linux y Mac va en `os/unix.rs`.
- Entregan su parte a `os/`: `run.rs`, `machine.rs`, `job.rs`, `signals.rs`, `login.rs`, `identity.rs` y `config.rs`. `run.rs` queda sin condiciones de sistema. La hora local de `board.rs` se queda donde está.
- Se descartó una lista de puertos con piezas intercambiables: aquí nunca hay dos sistemas en el mismo programa, y con datos de entrada las pruebas no necesitan piezas falsas.
- Cada paso mueve código sin cambiar lo que hace. En cada uno corren las pruebas de Linux y se compila para Windows. Las de Windows y Mac corren con `comprobaciones`.

Una prueba lee los archivos de `core/` y falla si aparece `target_os`, `cfg(unix)`, `cfg(windows)`, `std::process`, `std::fs`, `std::net`, `libc`, `sysinfo`, `ureq`, `Instant::now`, `SystemTime::now`, `crate::os` o `crate::http`. `cfg(test)` se permite. Es una ayuda, no una garantía, y vive fuera de `core/`.

### 2. La pieza de Mac

- **Procesos**: los mismos dos de Linux. El de afuera se vuelve a lanzar con `current_exe` y la misma variable interna. Mac no avisa cuando muere el padre, así que cada uno comprueba al otro cada 500 ms como máximo.
- **Grupo**: la prueba comparte el de la terminal, para poder leer el teclado. Por eso nunca se cierra por grupo, que mataría también a `coord`.
- **Cierre**: los dos procesos miran la lista de descendientes cada 500 ms y recuerdan los vistos, por número e inicio, para no confundir un número reutilizado. Al cerrar se mira otra vez, en vueltas, hasta 2 segundos, como en Linux.
- **Señales**: SIGINT y SIGHUP se toman como de la terminal, que ya avisó a la prueba, y no se reenvían. SIGTERM se reenvía una vez. Después valen los mismos 5 segundos, y un segundo aviso cierra ya. Mac no tiene `sigtimedwait`: se bloquean igual y se leen con `sigpending` y `sigwait`.
- **Medidas**: RAM total y disponible, CPU y la RAM residente de cada proceso. La memoria compartida puede contarse más de una vez. La temperatura va vacía.

**Límites de Mac**, que se escriben en los README:
- Un proceso que nace y se separa entre dos miradas, o después de la última, puede escaparse.
- Si los dos `coord` mueren a la vez, nadie cierra la prueba.
- Si un programa manda SIGINT solo a `coord`, la prueba no lo recibe y se corta a los 5 segundos.
- La memoria compartida puede contarse más de una vez, y sin tablero eso puede cortar antes una prueba.
- No hay temperatura.

Se descartó vigilar con `kqueue`: agrega código sin un Mac donde medir si hace falta.

### 3. Compilar solo a pedido

Los tres flujos quedan solo con `workflow_dispatch` y sus archivos intermedios con `retention-days: 1`.

**Publicar.** La persona crea la etiqueta y lanza el flujo sobre ella (`gh workflow run release.yml --ref v0.3.0`). Así siguen valiendo los controles que comparan la etiqueta con los archivos, y lanzado desde `main` falla sin publicar. `binarios` corre antes las pruebas en Linux, con el mismo destino `musl` que se entrega, y en Windows. Mac no frena la publicación mientras no se publique para él. La web, que entrega los instaladores, se despliega cuando la versión ya está publicada.

Se descartó escribir la versión a mano al lanzar: se podría publicar un código distinto del de la etiqueta.

**Limpiar.** A mano, con la lista a la vista: quedan las dos últimas versiones de cada programa y las que nombren `install.sh`, `install.ps1` o `api/Dockerfile`. La etiqueta se conserva. Junto a la lista se dice: «Esta lista no sabe qué versiones usan los tableros ya instalados». Se atienden las dos últimas versiones del servidor. Se descartó borrar solo: un tablero ya instalado entrega el instalador de su propia versión, y si esa versión no está, no puede conectar PCs nuevas.

### 4. Comprobar sin gastar

- Linux, en el contenedor de pruebas.
- Windows, `cargo check --tests` en el contenedor en cada paso.
- Mac, el mismo control en el contenedor, sin enlazar. Si no se puede sin las herramientas de Apple, en `comprobaciones`.
- La muerte de `coord` se prueba con un límite de 5 segundos en los tres sistemas y con procesos que duran mucho más.
- `comprobaciones` suma Mac y se lanza a pedido: antes de mover código, al terminar y antes de cada publicación. No publica nada.

## Risks / Trade-offs

- [Un error al subir cambios ya no avisa solo] → `AGENTS.md` pide lanzar `comprobaciones` antes de publicar.
- [Reordenar puede romper algo] → en cada paso corren las pruebas de Linux y se compila para Windows; las de Windows corren al terminar.
- [Mac puede romperse otra vez] → `comprobaciones` lo prueba antes de publicar, pero depende de que se lance.
- [Un tablero más viejo que las dos últimas versiones pierde su descarga] → se avisa al borrar.
- [La RAM disponible de Mac puede significar otra cosa] → no está medida.
- [Mac queda sin probar en la PC de una persona] → los README dicen «sin probar».
- [Las versiones se acumulan si nadie limpia] → es un paso escrito de cada publicación.
