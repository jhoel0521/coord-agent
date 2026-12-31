# Tareas

Después de `cli-multiplatform`, que fija las rutas finales de `cli/src/`. En los puntos 1 y 2, primero una prueba que falle.

## 1. Servidor

Archivos: `api/database/migrations/`, `api/src/{app.rs,routes/,models/host.rs,coord/stations.rs}`, `api/src/http/handlers/agent/monitor.rs`, `api/src/http/handlers/human/{host,board}.rs`, `api/src/http/middleware/php.rs`, `api/src/http/handlers/agent/mod.rs`, `api/tests/{monitor,tablero,base_de_php}.rs`.

- [x] 1.1 Crear las cuatro columnas de `hosts`; verificar que las filas existentes no cambian que el reporte de un agente no borra el disco y que `la_migracion_nueva_solo_agrega_la_columna` espera también el cambio de `hosts`
- [x] 1.2 Crear `POST /api/v1/monitor`; verificar que guarda, que el pedido vacío no escribe datos y que rechaza una credencial de agente (403), 41 programas, un nombre con ruta, un grupo desconocido y `host` sin `tasks` (422)
- [x] 1.3 Crear `GET /api/ui/hosts/{id}`; verificar que tras pedirlo el monitor recibe `live: true`, que a los 30 segundos vuelve a `false`, que dos personas mirando no se estorban, que una lista y un disco de 11 minutos no salen, que `machine_id` no se muestra y que una PC inexistente da 404
- [x] 1.4 Crear `POST /api/v1/monitor/remove`; verificar que borra la credencial y los datos, que con la de un agente da 403, que las de los agentes siguen, que una PC que solo tenía el monitor sale del tablero y que revocarlo desde el tablero también borra los datos

## 2. Programa

Archivos: `cli/src/{main,http,identity,login,monitor}.rs`, `cli/src/os/`, `cli/tests/monitor.rs`, `web/public/install.sh`.

- [x] 2.1 Excluir `monitor` al buscar la única credencial y al deducir la herramienta; verificar que `coord status` responde igual con y sin el monitor conectado
- [x] 2.2 Armar la lista de programas; verificar en Linux: un programa de cinco procesos sale en una línea con 5; una prueba lanzada por un agente sale en Pruebas; `claude` sale con ese nombre; uno de otro usuario sale en Sistema; una clave en los argumentos no aparece en lo enviado; `kworker/0:1` sale como `kworker`; `node` dentro y fuera de una prueba son dos líneas; los 20 se eligen después de sumar
- [x] 2.3 Medir el disco; verificar que sube al escribir un archivo grande, que el espacio libre coincide con `df` y que sin dato va vacío
- [x] 2.4 Escribir `coord monitor run`, con la conexión reutilizada; verificar con horas inventadas y con un tablero falso: un envío al arrancar y cada 5 minutos, otro apenas vuelve la red, cada 5 segundos con `live`, 30 segundos de pausa tras un fallo, fin sin reinicio con 401 y envío inmediato si el reloj saltó
- [ ] 2.5 Escribir `install`, `remove` y `status`; verificar en Linux que sin aprobación, sin tablero guardado o sin `systemd` de usuario no queda nada, que tras revocarlo `install` pide otra credencial y vuelve a informar, `status` activo, detenido y revocado, que tras cerrar y abrir la sesión vuelve a informar, que `remove` no deja archivos ni credencial, también sin red, y el mensaje en Windows y Mac
- [ ] 2.6 Reiniciar el monitor al final de `install.sh` si estaba activo; verificar que después corre la versión nueva que no lo activa si no lo estaba y que una PC sin servicios de usuario termina bien la instalación
- [x] 2.7 Medir 10 minutos en cada ritmo, con un tablero falso que conteste siempre lo mismo; verificar los tres límites del diseño

## 3. Web

Archivos: `web/src/app/{Hosts,HostDetail,Settings}.tsx`, `web/src/lib/{api,types,format,demo}.ts`.

- [x] 3.1 Crear la ventana de detalle, que se abre desde el panel de la PC: recursos arriba, los cuatro grupos, orden por RAM o CPU y la hora de la lista. Consulta cada 5 segundos solo abierta y visible; verificar a 360 y 1440 px, en claro y oscuro, y con teclado
- [x] 3.2 Mostrar los tres estados: «Monitor activo», «Monitor sin señales desde las 14:05» y «Monitor apagado. Para activarlo, corra en esa PC: coord monitor install»; verificar cada uno, y el monitor caído con un agente activo
- [x] 3.3 Mostrar «Monitor de la PC» en Ajustes y al aprobar la conexión, y corregir el aviso al revocarlo: «Esta PC dejará de informar sola. Sus agentes siguen igual.»; verificar que el aviso de las demás no cambió

## 4. Cierre

- [x] 4.1 Escribir en los dos README cómo activarlo y quitarlo, qué se envía, qué no y que por ahora es solo para Linux; verificar que dicen lo mismo
- [x] 4.2 Con permiso, copiar la base y publicar el servidor; verificar que el tablero abre y que un `coord` anterior reporta
- [x] 4.3 Con permiso, subir los números de versión y publicar `coord`; verificar que se descarga
- [ ] 4.4 Con permiso, publicar la web y activar el monitor en la PC de desarrollo; verificar desde el celular, sin agentes trabajando, y tras cerrar y abrir la sesión, que le toca a la persona

## Cierre del 2026-12-31

La persona pidió archivar. El código está publicado en la 0.4.0. Las casillas sin marcar no se comprobaron: 2.5, 2.6, 4.4.
