# Propuesta

## Why

`coord` es un proyecto abierto y tiene que servir en Windows, Mac y Linux. Hoy las diferencias de cada sistema están mezcladas con las reglas del programa, y con las mejoras de `linux-parity`, `coord` dejó de compilar en Mac sin que nadie lo notara.

Además, la persona que mantiene el proyecto quiere que en GitHub nada corra solo y que no se acumulen versiones.

## What Changes

- **Las reglas separadas del sistema**: cuándo entra una prueba, cuándo se corta y qué se avisa se escriben una sola vez. Cada sistema es una pieza aparte.
- **Mac vuelve a compilar**, con su propia pieza. Sus pruebas corren en GitHub a pedido; nadie lo probó en su PC. Todavía no se publica para descargar.
- **Lo que un sistema no permite se dice** en una tabla de los README.
- **Los tres flujos de GitHub Actions corren solo a pedido**: `comprobaciones`, `binarios` y `servidor`.
- **Publicar `coord` prueba y compila Linux y Windows.** Si algo falla, no se publica nada.
- **Los archivos intermedios duran un día.** Las versiones viejas se borran a mano, viendo antes la lista.

## Capabilities

### New Capabilities

- `platform-support`: qué promete `coord` en cada sistema y dónde se dice lo que no se puede.
- `program-distribution`: cuándo se compila, para qué sistemas y cómo se limpia.

### Modified Capabilities

Ninguna. `linux-parity` limita en su propia spec «Always released» y «Detached processes belong to the test» a Windows y Linux.

## Impact

- **Programa**: orden nuevo de `cli/src/`, sin cambios en lo que hace en Linux y Windows.
- **GitHub**: los tres archivos de `.github/workflows/`.
- **Instalador**: `install.sh` dice en Mac que todavía no hay versión para descargar.
- **Documentación**: los dos README y `AGENTS.md`.
- Va después de `linux-parity`. `pc-monitor` y `queue-by-resources` van después de este.
