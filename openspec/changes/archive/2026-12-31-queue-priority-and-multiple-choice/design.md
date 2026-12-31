# Diseño

## Context

La cola vive en el servidor (`api/src/coord/leases.rs`), que hoy ordena por llegada. La prioridad actual es un script local que solo corre una cosa a la vez en una PC. Ver proposal.md para el motivo.

## Goals / Non-Goals

**Goals:** un solo lugar decide el orden; los agentes con el `coord` anterior siguen funcionando.

**Non-Goals:** prioridad por prueba o por agente; cortar pruebas en marcha; prioridad cuando el servidor no responde (ahí se conserva el orden de llegada en cada PC).

## Decisions

- **La lista es un ajuste** (`project_order`, nombres de proyecto) y no una columna por proyecto: los proyectos no tienen tabla propia. Un nombre que ya no existe se ignora.
- **El orden se calcula al repartir**: primero quien espera 60 minutos o más, luego el lugar del proyecto en la lista, luego la llegada. Lo que se aparta para quien espera antes no cambia. Se descartó guardar una prioridad en cada reserva, porque quedaría vieja al reordenar.
- **Guardar la lista vuelve a repartir** en todas las PCs, dentro de la misma transacción.
- **La respuesta múltiple sigue siendo texto**, una opción por renglón y al final lo escrito por la persona. Así el `coord` anterior la muestra sin cambios. Se descartó una tabla de elecciones: nadie consulta por opción.
- **`multiple` es una columna con valor `false`**, y entra en la comparación de «misma pregunta».

## Contrato de la API

- `POST /api/v1/decisions` y cada pregunta de `POST /api/v1/report`: campo opcional `multiple` (sí o no; sin él, no). `multiple: true` sin opciones se rechaza con 422.
- `GET /api/ui/board`: cada decisión trae `multiple`, y `settings` trae `project_order` (lista de nombres, vacía si no hay).
- `PUT /api/ui/project-order` con `{ "projects": ["a", "b"] }`: hasta 50 nombres de 255 caracteres como máximo, sin repetir. Guarda, vuelve a repartir en todas las PCs y devuelve `{ "project_order": [...] }`.
- `POST /api/ui/decisions/{id}/answer`: sin cambios. En una pregunta múltiple la web manda las opciones elegidas, una por renglón y en el orden de la pregunta, y al final lo escrito por la persona.
- `POST /api/v1/leases/{id}/beat`: la respuesta agrega `waiting`, cuántas esperan en esa PC. Si falta, el programa no lo menciona.

## Risks / Trade-offs

- [Un proyecto con prioridad y muchas pruebas demora al resto] → el tope de 60 minutos.
- [Sin `turno.sh` pueden correr varias pruebas livianas a la vez] → el servidor ya cuenta RAM y CPU, y solo deja una pesada.
- [Una opción con saltos de línea confundiría los renglones] → el servidor los convierte en espacios.

## Migration Plan

1. Publicar el servidor con copia previa de la base; la migración solo agrega una columna.
2. Publicar la web.
3. Publicar el `coord` nuevo, actualizar la skill y retirar `turno.sh` cuando no quede nadie en su cola.

Para volver atrás: la imagen anterior funciona con la columna nueva, porque la ignora.
