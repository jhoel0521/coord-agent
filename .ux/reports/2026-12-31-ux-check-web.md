# ux-check — web

- **Fecha**: 2026-12-31 · **Skill**: ux-check · **Estándar**: 0.3.0
- **App / plataforma**: web, celular y computadora · **Stack**: Astro, React y Tailwind 4
- **Método**: scan.mjs, detector de impeccable, lectura del código, recorridos y capturas con Chromium a 320, 360, 768 y 1440 px, en claro y oscuro, contra un servidor falso. Candidatos: 0 confirmados, 0 reclasificados, 10 descartados.

## Veredicto: LISTA CON NOTAS

| ❌ Bloqueante | 🟠 Mayor | 🟡 Menor | 💡 Sugerencia | ❔ Sin comprobar |
|---|---|---|---|---|
| 0 | 0 | 1 | 1 | 3 |

## Resumen
Los recorridos terminan en los tres anchos sin desplazamiento lateral. Los diez candidatos del escáner eran botones de ícono cuyo nombre llega por `label`, el foco por programa de títulos y del historial, y una casilla. Durante la revisión se corrigieron dos títulos principales por página en la computadora, el campo tapado al abrirse el teclado y una cita que se salía de su globo.

## Hallazgos
- 🟡 **Nombre largo cortado**: con más de dos renglones, el nombre del agente se corta en la cabecera del chat del celular (`web/src/app/AgentChat.tsx`). El completo está al tocarlo.
- ✅ **«Prueba cortada» se marcaba por dispositivo**: corregido; se marca en el servidor, como las tarjetas.
- 💡 **Buscar sin tildes**: «catalogo» no encuentra «catálogo». La pantalla lo dice.

## Lista de ux-laws
- ✅ Fitts, tamaño: 48 px al tacto y 40 con mouse. Mensaje y Tarea miden 40 a la vista y 48 al tocar.
- ✅ Fitts, alcance: menú y caja de escribir abajo. Buscar y Ajustes van arriba en el celular.
- ✅ Fitts, separación: 8 px o más, y 16 entre Aprobar y Rechazar.
- ✅ Hick: 4 lugares en el menú; una pregunta abierta por vez; sin formularios de más de 3 campos.
- ✅ Hick, acción principal: un solo botón lleno por recuadro.
- ✅ Jakob, Miller: bandeja de mensajes conocida; chats por proyecto e historial por día.
- ✅ Apogeo y final: responder confirma en el lugar, con lo que se envió.
- ✅ Estética: 4 tamaños de letra, una familia, un juego de íconos, pasos de 4 px.

## ❔ Por comprobar
- Teclado real de Android y de iPhone: se simuló achicando la ventana.
- Lector de pantalla real.
- Avisos en un teléfono: exigen https.

## Diferencias con el estándar
Ninguna. Los contrastes pasan con `tokens.mjs`.
