# Propuesta

## Why

El tablero solo conoce el estado de una PC cuando un agente empieza, reporta o corre una prueba. Si ninguno hace nada, muestra datos viejos y la persona no sabe qué está usando su PC.

## What Changes

- **La PC informa sola cada 5 minutos**, con un servicio chico de `coord`, haya agentes o no.
- **Administrador de tareas en el tablero**: RAM, CPU, disco, temperatura si hay un sensor confiable, y los programas que más usan, en orden.
- **Al mirar una PC, se actualiza cada 5 segundos**; al dejar de mirarla, vuelve a los 5 minutos.
- **Todo agrupado**: pruebas de `coord`, agentes, programas y sistema.
- **La persona lo activa y lo quita** con una orden. Nunca se instala sin pedirlo. Solo informa con la sesión iniciada, y mientras tanto pregunta al tablero cada 5 segundos si alguien mira.
- **Primero en Linux.** En Windows y Mac, la orden dice que todavía no está disponible.

## Capabilities

### New Capabilities

- `pc-monitor`: cómo informa cada PC su estado y qué se ve en el tablero.

### Modified Capabilities

Ninguna.

## Impact

- **Programa**: orden `coord monitor` y su arranque automático en Linux.
- **API**: rutas para informar, dar de baja y ver el detalle; columnas nuevas en las PCs. No guarda historia.
- **Web**: ventana de detalle de cada PC.
- **Instalador**: `install.sh` reinicia el monitor si estaba activo.
- **README**: qué se envía y qué no.
- Va después de `cli-multiplatform` y antes de `queue-by-resources`. Este cambio es el que mide el disco.
