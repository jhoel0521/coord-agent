# Propuesta

## Why

La cola deja recursos sin usar: corre una sola prueba grande por PC, aunque quede lugar. Además, la persona no puede adelantar una prueba puntual ni saber cuánto falta. Y una compilación que llena el disco falla a mitad de camino y puede dejar la PC sin poder guardar nada.

Un límite configurable de pruebas grandes no alcanza: seguiría contando pruebas en vez de lo que de verdad cabe.

## What Changes

- **Entran todas las que quepan** según RAM y CPU. Desaparece el límite de una sola prueba pesada, salvo entre versiones anteriores de `coord`.
- **`coord` recuerda y avisa**: guarda cuánta RAM usó y cuánto tardó cada prueba, y al terminar le dice al agente cuánto conviene pedir. Todavía no cambia lo que el agente pide.
- **Adelantar una prueba**, una sola vez, desde el chat o el tablero. Nada se detiene y el resto conserva su orden.
- **Tiempo estimado**: cuánto le falta a cada prueba en marcha y qué lugar tiene cada una de la cola, en el tablero y con `coord status`.
- **Poco espacio en disco**: `coord` avisa, y si casi no queda, no corre la prueba.

Sin tablero se sigue de a una, como hoy.

Queda para un cambio posterior, con datos reales: que lo aprendido decida cuánto reservar, decir a qué hora entraría cada una, varias a la vez sin tablero, y que un disco muy ocupado frene la cola. Lo último usará lo que mida `pc-monitor`.

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities

- `resource-leases`: varias pruebas a la vez, aviso de lo usado, adelanto puntual, tiempo estimado y espacio en disco.

## Impact

- **API**: una tabla nueva, columnas en las reservas, el reparto y las rutas para adelantar.
- **Programa**: el candado de la PC, la orden `coord next` y más datos en `coord status`.
- **Web**: tiempos y botón «Poner primera».
- **Skill, los dos README y `AGENTS.md`**, que describen el límite viejo.
- Va después de `cli-multiplatform` y de `pc-monitor`. Cambia requisitos de `add-agent-coordination` y `queue-priority-and-multiple-choice`, que se archivan antes que este.
- Las versiones anteriores de `coord` siguen funcionando, con su límite de una pesada.
