# Propuesta

## Why

La persona quiere una cola con prioridades, y hoy ese orden vive en un programa aparte de una sola PC. Además, cada pregunta admite una sola opción, aunque a veces convenga elegir varias.

## What Changes

- **Orden de proyectos en Ajustes**: la persona ordena los proyectos que pasan primero en la cola. Vale para todas las PCs. Los proyectos fuera de la lista van después, por orden de llegada.
- **Nadie espera sin fin**: quien lleva 60 minutos en la cola pasa adelante, sea cual sea su proyecto. Una prueba en marcha nunca se corta para dar paso a otra.
- **Avance en la terminal**: `coord run` dice cada 5 minutos cuánto lleva la prueba y, a los 30, pide partirla. No la corta.
- **Se retira el programa aparte** (`turno.sh`): la skill vuelve a usar solo `coord run`.
- **Preguntas de opción múltiple**: el agente puede marcar una pregunta como múltiple. La persona marca una o varias opciones, agrega algo con sus palabras si quiere, y envía.

Sin cambios: una sola prueba pesada a la vez por PC; las livianas corren juntas si caben.

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities

- `resource-leases`: orden de la cola, límite de espera y avance en la terminal.
- `decisions`: preguntas con varias opciones a la vez.

## Impact

- **API**: una columna nueva en las preguntas, un ajuste nuevo y el orden de la cola. Versión nueva del servidor.
- **Web**: lista ordenable en Ajustes y casillas en Decisiones.
- **CLI y skill**: avance de la prueba y campo `multiple`. Versión nueva del programa.
- **Datos**: las preguntas y respuestas actuales no cambian.
