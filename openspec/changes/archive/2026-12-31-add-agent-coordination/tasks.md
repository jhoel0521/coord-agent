# Tasks

Ocho agentes escriben y uno coordina, integra y despliega. La marca (8.5) ya está hecha. El grupo 1 deja la base, que se guarda en un commit antes de seguir; la tarea 8.1 empieza al mismo tiempo. Después los grupos 2 a 8 corren en paralelo: cada agente toca solo los archivos que nombra su grupo y corre solo sus pruebas. Los archivos que solo nombra el grupo 1 los cambia después quien coordina, a pedido.

Compilar, correr `pnpm build` o abrir el navegador se hace por turnos, para no repetir el cuelgue: el agente pide turno a quien coordina y avisa al terminar. Si algo falla por un archivo ajeno, avisa y no lo toca.

**Primera entrega**, para que los agentes detenidos sigan: todo menos 3.4, 5.2, 5.4, 8.2 y 9.6, y solo en la primera PC, porque las demás necesitan los binarios de 8.2. **Segunda entrega**: esas cinco.

## 1. Base y puntos de unión

Archivos de 1.1: `api/{database,src/routes,src/config,src/models,src/http/middleware}/`, `api/Cargo.*` y las firmas de `api/src/coord/`. De 1.2: `web/{package.json,pnpm-lock.yaml,tsconfig.json}` y lo que nombra la tarea. De 1.3: `cli/Cargo.*`, las firmas de `cli/src/` y `skill/coord-agent/SKILL.md` provisional.

- [x] 1.1 API (agente 1): llevar el borrador a credenciales, solicitudes de login, puestos y sesiones, y declarar rutas, accesos y puntos de unión, con todas las columnas del contrato (también `machine_id`, `sub` y `example`), un contador de lecturas bajas por reserva, sin `unique` en el nombre de la PC, con PHP ^8.4, los valores de la decisión 6 en `config/` y sin el usuario de ejemplo del sembrador; verificar que `php artisan migrate:fresh` termina sin error y que `php artisan route:list` muestra cada ruta del contrato
- [x] 1.2 Web (agente 3): `web/src/lib/{types,api}.ts`, colores y tipografías, `typescript` ^6 y `App` con el lugar de cada pantalla; verificar que `pnpm build` termina sin error
- [x] 1.3 Programa (agente 5): comandos, módulos y firmas de `cli/src/`, y una skill provisional que `coord` incluye al compilar; verificar que `cargo check` termina sin error
- [x] 1.4 Servidor (coordinador): apenas estén el commit base y la 8.1, publicar la rama `release` y desplegar el esqueleto en Coolify, sin frenar a los demás grupos; verificar que responde por HTTPS y que la API escribe en el volumen

## 2. API: identidad, tablero y decisiones (agente 1)

Archivos: `api/app/Coord/Stations.php`, `api/app/Http/Controllers/Agent/{Login,Station,Decision}Controller.php`, `api/app/Http/Controllers/Human/{Session,Board,Card,Decision,Login,Host,Settings}Controller.php`, `api/tests/Feature/{Login,Station,Report,Decision,Board}Test.php`.

- [x] 2.1 Login por terminal y revocación; verificar con pruebas de cada escenario de `agent-identity` sobre login y credenciales
- [x] 2.2 Puestos, `Stations::resolve`, sesión única, reporte completo y `/status`; verificar con pruebas de puesto nuevo sin objetivo, objetivo que se conserva y que se reemplaza, puesto ocupado con y sin `take`, sesión desplazada, dos copias del proyecto, importante sin leer, reporte repetido y reporte de las 14:29
- [x] 2.3 Decisiones de punta a punta; verificar con pruebas de ida y vuelta, de que un agente recibe 403 al responder, de que otro puesto no ve ni aplica la respuesta, de una pregunta que cambia y de una respuesta que cambió antes de aplicarse
- [x] 2.4 Sesión de la persona, datos del tablero, lectura, PCs y ajustes; verificar con pruebas del límite de intentos, del filtro al marcar todo y de los agentes atrasados

## 3. API: reservas, horario y avisos (agente 2)

Archivos: `api/app/Coord/{Clock,Leases,Settings,Notifier}.php`, `api/app/Http/Controllers/Agent/LeaseController.php`, `api/app/Http/Controllers/Human/{Lease,Push}Controller.php`, `api/tests/Feature/{Lease,Push}Test.php`, `api/tests/Unit/ClockTest.php`.

Del borrador sirven el reparto de cupo y cola de `Leases`, `Settings` y casi todo `Clock`. Se corrige: `Clock::late` tolera 10 minutos antes de la hora y son 2, `mustDie` corta con una sola lectura, `max_heavy` sobra y falta el 422 de lo que nunca cabría. `Clock::next` sigue sin tolerancia (a las 14:29 da 14:30): los 2 minutos los suma solo `/report`.

- [x] 3.1 Horario; verificar con pruebas a las 14:05, 14:29, 14:30, 21:45, 21:59, 22:00, 22:10, 07:20, 07:59 y 08:00, y en modo viaje
- [x] 3.2 Reservas, cola, vencimiento y corte por falta de RAM; verificar con una prueba por escenario de `resource-leases` que decide el servidor, de la tarjeta de una prueba cortada y de que otra PC no puede latir ni liberar una reserva ajena
- [x] 3.3 Comprobar la carrera: dos procesos piden a la vez una prueba pesada sobre el mismo archivo SQLite; verificar en 20 repeticiones que siempre corre una sola
- [x] 3.4 Avisos push con resumen al volver; verificar con pruebas de aviso agrupado, silencio nocturno, resumen de las 08:00 y suscripción vencida que se borra

## 4. Web: tablero (agente 3)

Archivos: `web/astro.config.mjs`, `web/src/pages/`, `web/src/app/{App,Login,Header,Filters,Attention,Project,Agent,Kanban,Card,Hosts}.tsx`, `web/src/components/`.

- [x] 4.1 Entrada, cabecera, filtros en la dirección y consulta cada 5 segundos; verificar en el navegador con datos de ejemplo que recargar conserva el filtro
- [x] 4.2 Bloque destacado y una sección por proyecto con su avance, sus agentes con objetivo y barra, y sus columnas; tarjetas, Leído, deshacer y Marcar todo; verificar con dos proyectos en el navegador a 360 px y a 1440 px, en claro y en oscuro
- [x] 4.3 PCs con RAM libre y reservada, pruebas en marcha y cola con su motivo; verificar con una PC con sensor, una sin sensor y una sin señales

- [x] 4.4 Diseño con Impeccable (agente 8), en los componentes comunes, la entrada y después todas las pantallas; verificar cada punto de «Acceptance» en `DESIGN.md` con capturas, medidas de los bordes y las órdenes `detect`, `critique` y `audit`

## 5. Web: decisiones, ajustes, aprobación y avisos (agente 4)

Archivos: `web/src/app/{Decisions,Settings,Activate}.tsx`, `web/src/lib/push.ts`, `web/public/{sw.js,manifest.webmanifest}`.

- [x] 5.1 Bandeja con contador, respuesta con un toque o con palabras y cambio de respuesta; verificar que un texto a medio escribir no se pierde cuando el tablero se actualiza
- [x] 5.2 Ajustes de ventana, modo viaje, PCs, credenciales y límites; verificar que revocar pide confirmación
- [x] 5.3 Pantalla de aprobación de `/activar`; verificar aprobar, rechazar, código vencido, visita sin sesión y PC con un nombre ya usado
- [x] 5.4 Aplicación instalable y avisos por dispositivo; verificar que activar, probar y desactivar funciona en Chrome

## 6. Programa: conexión, identidad y reportes (agente 5)

Archivos: `cli/src/{main,config,http,identity,login,board,skill}.rs`.

- [x] 6.1 `login`, detección de la herramienta y credenciales locales; verificar con pruebas de la detección y del archivo guardado
- [x] 6.2 `start` con objetivo, carpeta principal, proyecto y sesión viva; verificar con pruebas en una copia, en un worktree, en dos copias, con un proceso ya cerrado y con una sesión reiniciada en el mismo proceso
- [x] 6.3 `report`, `ask`, `answers`, `applied`, `status` y `skill install`; verificar con pruebas de lectura de JSON en UTF-8, con BOM y en UTF-16

## 7. Programa: pruebas con reserva (agente 6)

Archivos: `cli/src/{run,machine,job,lock}.rs`, `cli/tests/run.rs`.

- [x] 7.1 Medir RAM, CPU y temperatura; verificar con pruebas que un valor fijo o imposible se descarta y que se lee el formato de LibreHardwareMonitor
- [x] 7.2 `coord run` con espera, latidos y procesos atados, empezando por estos últimos y avisando a quien coordina si no se cumplen; verificar que un comando que termina con 7 devuelve 7, que `coord run -- pnpm --version` funciona en Windows y que, al matar a `coord` desde la herramienta del agente, terminan la prueba y los procesos que ella lanzó
- [x] 7.3 Corte por falta de RAM y funcionamiento sin servidor; verificar con lecturas simuladas, sin llenar la memoria de la PC, y con dos procesos a la vez sin servidor y sin `coord start`

## 8. Despliegue, skill y documentación (agente 7)

Archivos: `api/Dockerfile`, `api/docker/`, `web/Dockerfile`, `web/Caddyfile`, `web/public/install.{ps1,sh}`, `docker-compose*.yml`, `.github/workflows/`, `skill/coord-agent/SKILL.md`, `README.md`, `README.es.md`.

- [x] 8.1 Imágenes y compose para Coolify con límites de memoria, volumen, registros rotados y sin puertos publicados; verificar que `docker compose config` es válido, que pasa las variables de la decisión 11 y que ningún archivo trae una contraseña (el servidor se prueba en 1.4)
- [x] 8.2 Pruebas y binarios de Windows y Linux en GitHub Actions; verificar que el archivo es válido y que el instalador baja por HTTPS una versión fija, comprueba la suma y no deja el binario si no coincide
- [x] 8.3 Skill con la conexión en segundo plano, el ciclo de cada reporte, el reloj de la decisión 10, la regla de los subagentes, `coord run` en segundo plano y la prohibición de abrir el tablero, aprobar códigos o usar la sesión de otro puesto; verificar que cada comando que nombra existe en `coord --help`
- [x] 8.4 README en inglés y en español con instalación, uso y límites conocidos; verificar que los dos tienen las mismas secciones

- [x] 8.5 Marca, en `brand/`, `DESIGN.md`, `PRODUCT.md`, `web/public/icons/` y `web/src/tokens.css`: símbolo y logotipo en SVG, íconos `favicon.svg`, `icon-192.png`, `icon-512.png`, `icon-maskable-512.png`, `apple-touch-icon.png` y `badge-96.png`, y los colores de la decisión 13; verificar los contrastes con un cálculo y que el símbolo se reconoce a 16 px

## 9. Integración y producción (coordinador)


- [x] 9.1 Correr todas las pruebas y levantar las dos imágenes en local con la configuración de producción; verificar inicio de sesión, login por terminal, reporte, decisión y reserva de punta a punta, y que con `curl` un `POST` a `/api/ui` sin `X-XSRF-TOKEN` recibe 419
- [ ] 9.2 Desplegar la versión completa en Coolify; verificar HTTPS, inicio de sesión, que los datos sobreviven a un segundo despliegue y que un `X-Forwarded-For` inventado no evita el límite de intentos
- [x] 9.3 Instalar en la primera PC la skill y el `coord` compilado en ella con la skill final; verificar contra producción dos `coord run` a la vez, un comando que falla y un `coord` que muere
- [ ] 9.4 Conectar un agente real y comprobar con la persona la aprobación desde el celular
- [ ] 9.5 Entregar la línea que los agentes detenidos necesitan para sumarse; verificar que un agente nuevo de la primera PC se conecta solo con esa línea
- [ ] 9.6 Comprobar con la persona un aviso push en su celular

## 10. Migración a Laravel para Rust (api/)

Las tareas marcadas con [x] de los grupos 1 a 8 se hicieron con la versión PHP de `api/`. Esta sección las vuelve a hacer en Rust.

- [x] 10.1 Poner el proyecto Rust en `api/` y retirar el PHP en un commit aparte; verificar que GitHub Actions compila el binario de release y que el servidor no compila nada
- [x] 10.2 Migraciones con los mismos nombres de archivo, tablas, columnas, índices y cascadas que PHP; verificar que `migrate` sobre una copia de una base hecha por PHP no corre nada
- [x] 10.3 Fechas como `jiff::civil::DateTime` en UTC, con el formato de PHP; verificar con filas escritas por PHP en un filtro de `expires_at`, en un orden y en `decisions` con microsegundos
- [x] 10.4 Respuestas y errores iguales: `{"message": …}` en español también en `/api/ui` sin `Accept`, 419 en CSRF, 422 con JSON mal formado, 262144 bytes como máximo y sin CORS; verificar con `curl`
- [x] 10.5 Límites de `Throttle` y `Retry-After` como en PHP; `trust_proxies` solo con redes privadas; `TrustHosts` con 127.0.0.1 y localhost; verificar con una prueba de cada límite
- [x] 10.6 `updated_at` como en PHP: no cambia al leer una tarjeta, al cambiar solo de posición ni al retirar una tarjeta; verificar con pruebas
- [x] 10.7 Portar las pruebas de PHP de cada parte y correrlas una por una con `cargo test --test <parte>`; verificar que pasan sin aflojar ninguna
- [x] 10.8 Comparar la API de PHP y la de Rust con las mismas peticiones; verificar que el JSON, los códigos y los mensajes son iguales
  - Diferencias aceptadas: `/api/ui` rechaza cuerpos de más de 256 KB; `host` sin campos conocidos da 200 y no 500; `ram_mb` y `cpu_threads` con `true` valen 1 al decidir la cola.
- [x] 10.9 Ensayo con los mismos datos: PHP llena la base, Rust arranca sobre ella y PHP vuelve a abrirla; verificar que ninguna fila cambia y que una fila alterada a propósito se detecta
- [x] 10.10 Publicar y verificar en producción que los puestos, tarjetas y credenciales siguen ahí

## Workflow follow-up

- Archivar el cambio cuando la persona dé por buena la entrega.

## Cierre del 2026-12-31

La persona pidió archivar. El código está publicado en la 0.4.0. Las casillas sin marcar no se comprobaron: 9.2, 9.4, 9.5, 9.6.
