# Diseño

## Context

Hoy, en Linux, `coord run` lanza la prueba en su propio grupo de procesos y la sigue por el padre (`cli/src/job.rs`). Quien cambia de grupo y pierde a su padre deja de verse. En Windows lo resuelve el sistema con Job Objects. Ver el motivo en proposal.md.

Datos de esta PC (Ubuntu 26.04, núcleo 7.0): AppArmor restringe los espacios de usuario sin privilegios y el sensor de la CPU aparece como `k10temp Tctl`.

## Goals / Non-Goals

**Goals:** sin permisos de administrador, sin instalar nada y con el mismo binario estático; el código de Windows queda como está.

**Non-Goals:**
- Binario para ARM.
- Contar o cerrar lo que corre en Docker o lo que la prueba le pide a `systemd`: no descienden de `coord`.
- Cambiar cómo mide Windows, que también suma memoria compartida por proceso.
- Elegir a quién mata Linux cuando se queda sin memoria.

## Decisions

### 1. Dos procesos `coord` que se cuidan entre sí

```
coord (el que ve la terminal) ── coord trabajador ── prueba ── …
```

- El de afuera solo lanza al trabajador, le pasa las señales y devuelve su código.
- El trabajador hace todo lo de hoy: reserva, candado, latidos, medidas y corte.
- Los dos se declaran «subreaper» (`PR_SET_CHILD_SUBREAPER`): un huérfano pasa a colgar del más cercano en vez de irse a `systemd`.
- **Muere el de afuera** → el trabajador recibe una señal del núcleo (`PR_SET_PDEATHSIG`), corta la prueba en el momento y libera la reserva.
- **Muere el trabajador** → sus procesos pasan al de afuera, que los cierra, lo dice y termina con 1. El candado lo suelta el sistema.
- La prueba también lleva `PR_SET_PDEATHSIG`, por si matan a los dos a la vez.
- El trabajador va en su propio grupo, para sobrevivir a un `kill -9` al grupo de la terminal. Se lanza desde `/proc/self/exe`, que sirve aunque el instalador reemplace el archivo a mitad de una prueba.

Alternativas descartadas:
- *Solo `PR_SET_PDEATHSIG`*: alcanza al hijo directo, no a los nietos.
- *Espacio de procesos (`unshare`)*: sería lo más parecido a un Job Object, pero Ubuntu lo restringe sin privilegios.
- *cgroup propio*: mata todo de una vez, pero necesita una sesión de `systemd` delegada (no hay en SSH ni en contenedores) y no se cierra solo al morir `coord`.
- *Vigilante aparte, hermano de la prueba*: al morir `coord` los huérfanos se irían a `systemd` y el vigilante los perdería.

### 2. Seguir por el padre y cerrar en vueltas

Con el «subreaper», todo lo que lanzó la prueba desciende siempre del trabajador; el grupo deja de usarse para medir y matar. Para cerrar: listar descendientes, matarlos y repetir hasta que no quede ninguno (2 segundos como máximo), porque alguno puede nacer mientras tanto. El trabajador también recoge a los huérfanos que terminan, sin quitarle a `Child` el código de la prueba.

Al terminar el comando se cierra lo que haya quedado, igual que en Windows al cerrarse el Job.

### 3. La prueba comparte el grupo de la terminal

La prueba va en el grupo del `coord` de afuera, que es el que la terminal tiene en primer plano. Así lee del teclado, recibe Ctrl+C directamente y Ctrl+Z la detiene junto con `coord`, mientras el trabajador sigue latiendo. Se descartó pasarle la terminal con `tcsetpgrp`, que obliga a devolverla en cada salida posible.

El aviso no se debe repetir: muchas herramientas toman un segundo Ctrl+C como «salga ya». Linux dice si una señal la mandó la terminal o un programa (`si_code`):
- de la terminal: la prueba ya la recibió y solo empieza la espera;
- de un programa: el trabajador se la manda a toda la prueba y empieza la espera.

`ctrlc` no da ese dato, así que en Linux se usa `libc`, que ya está; en Windows sigue `ctrlc`. Si `coord` empezó con SIGHUP ignorada (`nohup`), se respeta. La prueba arranca con las señales como las tendría sin `coord`.

### 4. RAM proporcional

Se suma `Pss` de `/proc/<pid>/smaps_rollup`, que reparte cada página entre quienes la usan. Si no se puede leer, se usa la memoria residente de hoy. `ram_free_mb` no cambia. Se descartó `RssAnon`: no ve la memoria compartida y cuenta de más la que se hereda sin copiar.

### 5. Revisión del resto

Cada sospecha necesita una prueba que falle; si no falla, se anota y no se toca el código.

| Parte | Sospecha | Arreglo si se confirma |
| --- | --- | --- |
| Sesión viva | La hora de inicio sale del reloj de la PC; si este se corrige, una sesión viva parece cerrada y otra puede tomar su puesto | En Linux, usar el tiempo desde el arranque (`/proc/<pid>/stat`) |
| Login | El navegador nace en el grupo de `coord` y puede cerrarse con él | Lanzarlo en su propia sesión |
| Login | Sin escritorio, `xdg-open` puede abrir un navegador de texto | No abrir nada sin `DISPLAY` ni `WAYLAND_DISPLAY` |
| Temperatura | Algunos Ryzen suman 10 a 27 °C a `Tctl`; como se toma la mayor, se frenarían pruebas sin motivo | Preferir `Tdie` si existe |
| Instalador | El archivo se mueve desde `/tmp`, que en Ubuntu es otro sistema de archivos: un corte deja `coord` a medias | Copiar al lado y renombrar |
| Instalador | En ARM dice «es para Linux de 64 bits», que confunde | Decir x86_64 |
| Skill | No dice que lo que deje corriendo la prueba se cierra | Agregarlo |

### 6. Cómo se comprueba

- **Contenedor**: Rust 1.99, Node y Python, `CARGO_BUILD_JOBS=4`, con tope de 4 hilos y 6 GB, y la compilación guardada en un volumen aparte. La persona autorizó no esperar a otras pruebas de la PC.
- **Datos**: `HOME` y `COORD_HOME` temporales y un tablero falso en `127.0.0.1`. La falta de RAM siempre se simula.
- **En esta PC, fuera del contenedor**: el binario final, porque ahí están `systemd`, AppArmor y una terminal reales.
- **Windows**: en el contenedor solo se puede revisar que compile (`cargo check --tests` para Windows). Sus pruebas corren en GitHub Actions al hacer push, que necesita permiso de la persona.
- Actions compila el programa con Rust 1.97.1: el código nuevo no usa nada posterior.

## Risks / Trade-offs

- [Alguien dejaba a propósito un servidor corriendo con `coord run`] → ahora se cierra, como en Windows; se dice en la skill y los README.
- [Matan con SIGKILL a los dos `coord` en el mismo instante] → la prueba muere, pero un nieto separado puede quedar vivo. Límite conocido, va en los README.
- [Un proceso `coord` más por prueba] → medido: 1 MB el de afuera y 2 MB el trabajador.
- [Leer `smaps_rollup` cuesta más con mucha memoria] → medido: 29 ms con 2 GB, cada 5 segundos.
- [La interrupción puede tardar 5 segundos más] → un segundo aviso o un SIGKILL cortan en el momento.

## Migration Plan

Sale con la próxima versión de `coord`. No cambia archivos guardados, salvo la hora de inicio de cada sesión en Linux, que se reescribe en el siguiente comando de esa sesión. Para volver atrás basta instalar la versión anterior.
