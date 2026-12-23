# Tasks

Siete agentes escriben y uno coordina, integra y despliega. El grupo 1 deja la base, que se guarda en un commit antes de seguir; la tarea 8.1 empieza al mismo tiempo. Después los grupos 2 a 8 corren en paralelo: cada agente toca solo los archivos que nombra su grupo y corre solo sus pruebas.

**Primera entrega**, para que los agentes detenidos sigan: todo menos 3.4, 5.2, 5.4 y 8.2. **Segunda entrega**: esas cuatro.

## 1. Base y puntos de unión

- [ ] 1.1 API (agente 1): llevar el borrador a credenciales, solicitudes de login, puestos y sesiones, y declarar rutas, accesos y puntos de unión; verificar que `php artisan migrate:fresh` termina sin error y que `php artisan route:list` muestra cada ruta del contrato
- [ ] 1.2 Web (agente 3): `web/src/lib/{types,api}.ts`, colores y tipografías, y `App` con el lugar de cada pantalla; verificar que `pnpm build` termina sin error
- [ ] 1.3 Programa (agente 5): comandos, módulos y firmas de `cli/src/`; verificar que `cargo check` termina sin error

## 2. API: identidad, tablero y decisiones (agente 1)

Archivos: `api/app/Http/Controllers/Agent/{Login,Station,Decision}Controller.php`, `api/app/Http/Controllers/Human/{Session,Board,Card,Decision,Login,Host,Settings}Controller.php`, `api/tests/Feature/{Login,Station,Report,Decision,Board}Test.php`.

- [ ] 2.1 Login por terminal y revocación; verificar con pruebas de cada escenario de `agent-identity` sobre login y credenciales
- [ ] 2.2 Puestos, sesión única y reporte completo; verificar con pruebas de puesto ocupado, sesión desplazada, sesión reiniciada en el mismo proceso, dos copias del proyecto, importante sin leer y reporte repetido
- [ ] 2.3 Decisiones de punta a punta; verificar con pruebas de ida y vuelta, de que un agente recibe 403 al responder y de que otro puesto no ve la respuesta
- [ ] 2.4 Sesión de la persona, datos del tablero, lectura, PCs y ajustes; verificar con pruebas del límite de intentos, del filtro al marcar todo y de los agentes atrasados

## 3. API: reservas, horario y avisos (agente 2)

Archivos: `api/app/Coord/*`, `api/app/Http/Controllers/Agent/LeaseController.php`, `api/app/Http/Controllers/Human/{Lease,Push}Controller.php`, `api/tests/Feature/{Lease,Push}Test.php`, `api/tests/Unit/ClockTest.php`.

- [ ] 3.1 Horario; verificar con pruebas a las 14:05, 14:29, 14:30, 21:45, 21:59, 22:00, 22:10, 07:20, 07:59 y 08:00, y en modo viaje
- [ ] 3.2 Reservas, cola, vencimiento y corte por falta de RAM; verificar con una prueba por escenario de `resource-leases` que decide el servidor
- [ ] 3.3 Comprobar la carrera: dos procesos piden a la vez una prueba pesada sobre el mismo archivo SQLite; verificar en 20 repeticiones que siempre corre una sola
- [ ] 3.4 Avisos push con resumen al volver; verificar con pruebas de aviso agrupado, silencio nocturno, resumen de las 08:00 y suscripción vencida que se borra

## 4. Web: tablero (agente 3)

Archivos: `web/astro.config.mjs`, `web/src/pages/`, `web/src/app/{App,Login,Header,Filters,Attention,Kanban,Card,Hosts}.tsx`, `web/src/components/`.

- [ ] 4.1 Entrada, cabecera, filtros en la dirección y consulta cada 5 segundos; verificar en el navegador con datos de ejemplo que recargar conserva el filtro
- [ ] 4.2 Bloque destacado, columnas, tarjetas, Leído, deshacer y Marcar todo; verificar en el navegador a 360 px y a 1440 px, en claro y en oscuro
- [ ] 4.3 PCs con RAM libre y reservada, pruebas en marcha y cola con su motivo; verificar con una PC con sensor, una sin sensor y una sin señales

## 5. Web: decisiones, ajustes, aprobación y avisos (agente 4)

Archivos: `web/src/app/{Decisions,Settings,Activate}.tsx`, `web/src/lib/push.ts`, `web/public/{sw.js,manifest.webmanifest,icons/}`.

- [ ] 5.1 Bandeja con contador, respuesta con un toque o con palabras y cambio de respuesta; verificar que un texto a medio escribir no se pierde cuando el tablero se actualiza
- [ ] 5.2 Ajustes de ventana, modo viaje, PCs, credenciales y límites; verificar que revocar pide confirmación
- [ ] 5.3 Pantalla de aprobación de `/activar`; verificar aprobar, rechazar, código vencido y visita sin sesión
- [ ] 5.4 Aplicación instalable y avisos por dispositivo; verificar que activar, probar y desactivar funciona en Chrome

## 6. Programa: conexión, identidad y reportes (agente 5)

Archivos: `cli/src/{main,config,http,identity,login,board,skill}.rs`.

- [ ] 6.1 `login`, detección de la herramienta y credenciales locales; verificar con pruebas de la detección y del archivo guardado
- [ ] 6.2 `start` con carpeta principal, proyecto y sesión viva; verificar con pruebas en una copia, en un worktree, en dos copias y con un proceso ya cerrado
- [ ] 6.3 `report`, `ask`, `answers`, `applied`, `status` y `skill install`; verificar con pruebas de lectura de JSON en UTF-8, con BOM y en UTF-16

## 7. Programa: pruebas con reserva (agente 6)

Archivos: `cli/src/{run,machine,job,lock}.rs`, `cli/tests/run.rs`.

- [ ] 7.1 Medir RAM, CPU y temperatura; verificar con pruebas que un valor fijo o imposible se descarta y que se lee el formato de LibreHardwareMonitor
- [ ] 7.2 `coord run` con espera, latidos y procesos atados; verificar que un comando que termina con 7 devuelve 7, que `coord run -- pnpm --version` funciona en Windows y que al matar a `coord` terminan sus procesos
- [ ] 7.3 Corte por falta de RAM y funcionamiento sin servidor; verificar con lecturas simuladas, sin llenar la memoria de la PC, y con dos procesos a la vez sin servidor

## 8. Despliegue, skill y documentación (agente 7)

Archivos: `api/Dockerfile`, `api/docker/`, `web/Dockerfile`, `web/Caddyfile`, `web/public/install.{ps1,sh}`, `docker-compose*.yml`, `.github/workflows/`, `skill/coord-agent/SKILL.md`, `README.md`, `README.es.md`.

- [ ] 8.1 Imágenes y compose para Coolify con límites de memoria, volumen, registros rotados y sin puertos publicados; verificar que `docker compose config` es válido y que el esqueleto responde por HTTPS en el servidor mientras se escribe el resto
- [ ] 8.2 Pruebas y binarios de Windows y Linux en GitHub Actions; verificar que el archivo es válido y que el instalador comprueba la suma del binario
- [ ] 8.3 Skill con la conexión en segundo plano, el ciclo de cada reporte, el reloj de :00 y :30, la regla de los subagentes y `coord run`; verificar que cada comando que nombra existe en `coord --help`
- [ ] 8.4 README en inglés y en español con instalación, uso y límites conocidos; verificar que los dos tienen las mismas secciones

## 9. Integración y producción (coordinador)

- [ ] 9.1 Correr todas las pruebas y levantar las dos imágenes en local con la configuración de producción; verificar inicio de sesión, login por terminal, reporte, decisión y reserva de punta a punta
- [ ] 9.2 Publicar el repositorio y desplegar en Coolify; verificar HTTPS, inicio de sesión y que los datos sobreviven a un segundo despliegue
- [ ] 9.3 Instalar en la primera PC la skill y el `coord` compilado en ella; verificar contra producción dos `coord run` a la vez, un comando que falla y un `coord` que muere
- [ ] 9.4 Conectar un agente real y comprobar con la persona la aprobación desde el celular y un aviso push
- [ ] 9.5 Entregar la línea que los agentes detenidos necesitan para sumarse; verificar que un agente nuevo se conecta solo con esa línea

## Workflow follow-up

- Archivar el cambio cuando la persona dé por buena la entrega.
