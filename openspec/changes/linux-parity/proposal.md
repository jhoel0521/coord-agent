# Propuesta

## Why

En Windows, todo lo que lanza `coord run` muere con él y se cuenta bien. En Linux no: una prueba puede quedar viva sin que nadie la vea, o cortarse por una medida inflada. La persona ahora trabaja en Ubuntu 26.04 y necesita la misma protección.

## What Changes

- **La prueba muere con `coord`**, también si a `coord` lo matan con SIGKILL o por falta de memoria.
- **Ningún proceso se pierde**: los que se separan de la prueba se siguen contando y se cierran con ella.
- **Lo que quede corriendo al terminar la prueba se cierra**, como ya pasa en Windows. Hoy en Linux sobrevive.
- **La memoria compartida se cuenta una sola vez**.
- **La prueba puede leer del teclado y limpiar al recibir Ctrl+C**: tiene 5 segundos; después, o con un segundo Ctrl+C, se corta. Si la PC se queda sin RAM, el corte sigue siendo inmediato.
- **Revisión en Linux** del instalador, el login, la temperatura, la skill y la detección de sesiones vivas. Se corrige solo lo que una prueba confirme.

Sin cambios: la API, la web, las órdenes y los códigos de salida. En Windows no cambia nada.

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities

- `resource-leases`: fin de la prueba con `coord`, procesos separados, medida de RAM, teclado e interrupción.
- `agent-identity`: una sesión viva se reconoce aunque cambie la hora de la PC, y el navegador del login no depende de `coord`.

## Impact

- **Programa**: `cli/src/{job,run,machine,main,login,identity}.rs` y `cli/tests/`. Sin dependencias nuevas.
- **Instalador, skill y README** (los dos idiomas): el límite de `kill -9` deja de existir.
- **Publicación**: hace falta una versión nueva para que llegue a las PCs. No entra en este cambio.
