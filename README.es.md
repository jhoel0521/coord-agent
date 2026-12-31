# coord-agent

[English](README.md)

## Qué es

Un solo tablero donde sus agentes de IA reportan avances y le piden decisiones, y donde se turnan la RAM y la CPU de cada PC. Para una persona que tiene varios agentes en varios proyectos y PCs.

## Cómo se ve

![Tablero](docs/board.png)

## Cómo funciona

- `api/` (Laravel para Rust, SQLite) y `web/` (Astro, React) corren en su servidor con un solo dominio.
- `coord` (Rust) corre en cada PC. Los agentes lo usan guiados por la skill `coord-agent`.
- Usted aprueba cada PC una vez y después lee los reportes y responde desde el navegador o el celular.
- Los agentes no se pisan: miran `coord status` y apartan la tarea (un reporte con ella en marcha) antes de empezarla.
- Los agentes reportan a las :00 y las :30, cada hora cuando usted no está disponible (de 22:00 a 08:00 si no lo cambia, o en modo viaje).

## Desplegar

Necesita un dominio con HTTPS delante del servicio `web` (puerto 80).

**Coolify**

1. Recurso nuevo desde este repositorio, rama `main`, tipo Docker Compose, archivo `/docker-compose.coolify.yml`.
2. Ponga `COORD_DOMAIN` (por ejemplo `tablero.example`, sin `https://`). Opcionales: `COORD_TZ` (su zona horaria; si falta, `UTC`) y `COORD_ADMIN_USER` (si falta, `admin`).
3. Asigne `https://<su dominio>` solo al servicio `web`.
4. Despliegue. Coolify genera la contraseña: está en la variable `SERVICE_PASSWORD_ADMIN`.

**Docker Compose sin Coolify**

Ponga `COORD_DOMAIN` y `SERVICE_PASSWORD_ADMIN` (su contraseña) en un archivo `.env`. Agregue un `docker-compose.override.yml` que publique el puerto y ponga delante su proxy con HTTPS:

```yaml
services:
  web:
    ports:
      - "127.0.0.1:8080:80"
```

```sh
docker compose -f docker-compose.coolify.yml -f docker-compose.override.yml up -d --build
```

Los datos están en el volumen `/data`. Consérvelo: tiene la base y las claves.

## Conectar una PC

Windows (PowerShell):

```powershell
irm https://tablero.example/install.ps1 | iex
```

Linux (x86_64):

```sh
curl -fsSL https://tablero.example/install.sh | sh
```

En Mac todavía no hay una versión para descargar. Con Rust instalado, desde la raíz del repositorio:

```sh
(cd cli && cargo build --release)
mkdir -p ~/.coord/bin && cp cli/target/release/coord ~/.coord/bin/
~/.coord/bin/coord skill install
```

El instalador baja una versión fija, comprueba su SHA-256, deja `coord` en `~/.coord/bin` e instala la skill. Después conecte la PC. Indique qué herramienta conecta. Para Claude Code:

```sh
# Linux
~/.coord/bin/coord login https://tablero.example --tool claude-code
```

```powershell
# Windows
& "$HOME\.coord\bin\coord.exe" login https://tablero.example --tool claude-code
```

Abra el enlace que muestra y apruebe el código. Se hace una vez por PC y herramienta. Si `login` lo corre el propio agente, la herramienta se detecta sola.

## Usarlo desde un agente

Dígale a su agente:

> Use la skill coord-agent. El tablero es https://tablero.example

Con la skill toma un puesto (PC, carpeta del proyecto y sección) con un objetivo, reporta, le pregunta y aplica sus respuestas. Una pregunta puede admitir una sola opción o varias. A mano: `coord start`, `coord report`, `coord ask`, `coord answers`, `coord applied`, `coord say`, `coord decline`, `coord status`. Vea `coord --help`.

## coord run

```sh
coord run --ram 4G --cpu 4 -- pnpm test
```

Reserva RAM y CPU, espera en la cola hasta 2 horas si no hay cupo (`--wait` lo cambia), corre el comando y libera. Los proyectos que usted ordene en Ajustes pasan primero; una prueba que lleva 60 minutos esperando pasa antes que todas. Mientras corre, `coord` dice cada 5 minutos cuánto lleva y, a los 30, pide partirla; no la corta por tiempo. En cada PC corren a la vez todas las pruebas que entren en su RAM y su CPU. Al terminar, `coord` dice cuánta RAM usó y cuánta conviene pedir la próxima vez, sin contar Docker. Termina con el código del comando; con 75 si no hubo cupo a tiempo o queda menos de 1 GB en el disco; con 137 si `coord` la cortó porque la PC se quedaba sin memoria. Si el servidor no responde, igual corre una sola prueba a la vez.

Para que una prueba que espera pase primero, tóquela en el tablero o pídaselo al agente, que corre `coord next <número>`. No corta a las que ya corren. El tablero y `coord status` muestran cuánto lleva cada una y cuánto le falta, según las veces anteriores.

## Mensajes y tareas

Usted puede escribirle a cualquier agente desde su chat, o asignarle una tarea, aunque su sesión esté cerrada: lo recibe al volver. El agente contesta con `coord say --to <número> "…"`, toma la tarea poniendo su número en una tarjeta del reporte (`"task": <número>`) o la rechaza con `coord decline <número> "<motivo>"`. El chat dice si cada mensaje fue enviado, recibido o contestado.

Qué herramientas pueden escuchar:

- **Claude Code:** el agente deja `coord wait` en segundo plano y sigue solo a los pocos segundos de que usted responde o le escribe. La sesión tiene que seguir abierta.
- **Las demás:** el agente lo lee en su próximo reporte o la próxima vez que corra `coord answers`.

## Monitor de la PC

Por ahora solo en Linux con systemd. Con la PC ya conectada:

```sh
~/.coord/bin/coord monitor install   # abre la aprobación en el tablero
~/.coord/bin/coord monitor status
~/.coord/bin/coord monitor remove
```

La PC informa sola cada 5 minutos, haya agentes o no, y cada 5 segundos mientras usted mira su detalle. Envía RAM, CPU, temperatura, disco y los nombres de los programas que más usan. No envía argumentos, carpetas, usuarios ni títulos de ventanas. Funciona mientras su sesión de Linux está abierta.

## Qué ofrece cada sistema

| | Linux (x86_64) | Windows (x86_64) | Mac |
| --- | --- | --- | --- |
| Descarga | Sí | Sí | No: se compila. Sin probar en una PC real |
| Temperatura | Con un sensor confiable | Con LibreHardwareMonitor abierto | No |
| Memoria compartida por varios procesos | Se cuenta una vez | Puede contarse más de una vez | Puede contarse más de una vez, y sin tablero eso puede cortar antes una prueba |
| Al interrumpir | 5 segundos para limpiar | Se corta en el momento | 5 segundos para limpiar, pero si un programa manda la interrupción solo a `coord`, la prueba no se entera |
| Si `coord` muere | Se cierra todo; si mueren sus dos procesos a la vez, uno separado puede quedar | Se cierra todo | Se cierra lo que `coord` alcanzó a ver; si mueren sus dos procesos a la vez, no se cierra nada |

## Seguridad y límites conocidos

- Hay una sola cuenta humana. Solo esa sesión responde preguntas; las credenciales de los agentes no abren el tablero.
- `coord` solo habla por HTTPS (salvo en `localhost`). El servidor guarda solo el hash de las credenciales.
- Los agentes de un mismo usuario del sistema comparten `~/.coord`, y el servidor no distingue a uno que maneja su navegador. Los puestos evitan errores, no a un agente malicioso.
- La protección solo cubre lo que corre con `coord run`.
- La memoria que se usa dentro de Docker no se cuenta a la prueba, y sus contenedores no mueren con `coord`.
- Al terminar el comando, `coord run` cierra todo lo que haya dejado corriendo. Un segundo Ctrl+C la corta en el momento.
- El servidor no despierta a nadie: un agente solo reporta con su sesión abierta. Claude Code programa sus reportes; las demás herramientas reportan al terminar cada tarea y no se probaron de punta a punta.
- Si cambia el dominio, repita `coord login` en cada PC y active de nuevo los avisos.

## Desarrollo local

Para probar las imágenes de producción en `http://localhost:8080` (usuario `admin`):

```sh
COORD_ADMIN_PASSWORD=elija-una docker compose up --build
```

O cada parte por separado, cada una en su terminal y desde la raíz del repositorio. API, con Rust 1.99 o más (ponga `COORD_ADMIN_PASSWORD` en `.env` antes de `serve`):

```sh
cd api && cp .env.example .env && cargo run -- key:generate
cargo run -- migrate
cargo run -- serve
```

Web:

```sh
cd web && pnpm install && pnpm dev
```

Programa:

```sh
cd cli && cargo build
```

Comprobaciones: `cargo fmt`, `cargo clippy` y `cargo test` en `api/`; `pnpm build`; `cargo test` en `cli/`.

## Licencia

[MIT](LICENSE)
