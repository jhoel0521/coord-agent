---
name: Coord
description: Bandeja de chats con agentes de IA, tablero y monitor de PCs.
colors:
  bg: "#f4f7fb"
  surface: "#ffffff"
  raised: "#eaeff7"
  border: "#7a8699"
  hairline: "#d5dde8"
  text: "#0b0f19"
  text-muted: "#4f5b6e"
  action: "#0b6b85"
  action-soft: "#e3eef2"
  on-action: "#ffffff"
  success: "#176b3a"
  warning: "#8a4b00"
  danger: "#b4232c"
  info: "#4648c8"
  shell: "#080c16"
  shell-action: "#00d2ff"
typography:
  display: { fontFamily: "Atkinson Hyperlegible Next Variable, system-ui, sans-serif", fontSize: "1.625rem", fontWeight: 700, lineHeight: "2rem" }
  title: { fontFamily: "Atkinson Hyperlegible Next Variable, system-ui, sans-serif", fontSize: "1.1875rem", fontWeight: 700, lineHeight: "1.5rem" }
  body: { fontFamily: "Atkinson Hyperlegible Next Variable, system-ui, sans-serif", fontSize: "1rem", fontWeight: 400, lineHeight: "1.5rem" }
  small: { fontFamily: "Atkinson Hyperlegible Next Variable, system-ui, sans-serif", fontSize: "0.875rem", fontWeight: 400, lineHeight: "1.25rem" }
rounded: { sm: "6px", md: "10px", lg: "16px", full: "999px" }
spacing: { 1: "4px", 2: "8px", 3: "12px", 4: "16px", 6: "24px", 8: "32px" }
---

# Diseño de Coord: «Formación»

## La idea
El logo son cuatro flechas neutras y una encendida. La web usa lo mismo: **cada agente es una flecha, y se enciende solo la que necesita a la persona**. Un proyecto es su formación de flechas. De un vistazo se ve quién espera, sin leer.

Se pensaron tres direcciones. «Bitácora», un registro con columna de horas, leía bien un chat pero no una bandeja. «Mesa de control», paneles densos, servía en la computadora y no en el celular. Se eligió «Formación» porque sale de la marca y funciona igual en una fila de 360 px y en tres columnas.

## Color
- `action` va solo donde la persona actúa: lo que espera, lo elegido y el botón principal. No va en avances, adornos ni enlaces.
- Las barras de avance y de recursos usan `info`; completas, `success`.
- Un estado lleva siempre ícono y palabra.
- El menú y los avisos breves son de tinta (`shell`) en claro y en oscuro: son el casco, y lo demás es la zona de trabajo.
- Claro u oscuro según el sistema. Valores y contrastes: `.ux/standard/tokens.json`, copiados en `web/src/styles/tokens.css`.

## Tipografía
Una familia, Atkinson Hyperlegible Next: distingue `0` de `O` y `1` de `l`, y aquí se leen códigos, horas y cantidades. Cuatro tamaños; el peso marca la jerarquía. Números tabulares en horas y medidas.

## Forma y espacio
- Pasos de 4 px. Radios: 10 en controles, 16 en lo que agrupa, completo en contadores.
- Controles de 48 px al tacto y 40 con mouse.
- Un recuadro es algo que se atiende o una PC. El texto del agente va sin globo; el de la persona, en uno. Nada de recuadros dentro de recuadros, salvo opciones y campos.
- Sombra solo en lo que flota: avisos, ventanas y «Lo último».

## Disposición
| Ancho | Menú | Chats | Tablero |
|---|---|---|---|
| menos de 768 | abajo, 4 lugares | lista o chat | una parte por vez |
| desde 768 | a la izquierda, con Buscar y Ajustes | lista o chat | columnas |
| desde 1024 | igual | lista y chat | columnas |
| desde 1280 | igual | y el agente con su PC | y el avance al costado |

- En un chat del celular, la caja de escribir ocupa el lugar del menú.
- La altura sale de `visualViewport`: con el teclado abierto la pantalla se achica y nada queda tapado. El menú se oculta mientras se escribe.
- Los márgenes seguros van en `safe-x`, `safe-top` y `safe-bottom`.
- Nada se desplaza de costado.

## Movimiento
140 ms en controles y 220 ms en lo que aparece, con salida rápida. Un solo gesto propio: al responder, el estado **sale** hacia adelante, como la flecha. Con «reducir movimiento» no hay animaciones.

## Piezas
- `AgentMark` y `Formation` (`web/src/ui/Arrow.tsx`): la flecha y el grupo.
- `Door` (`web/src/ui/Door.tsx`): entrar y aprobar una PC. La formación completa sobre la tinta, a la izquierda desde 768 px y arriba en el celular; al entrar, la flecha encendida sale adelante. Es el único lugar donde la flecha adorna.
- `Question` (`web/src/app/Question.tsx`): igual en «Para usted» y en el chat. Elegir no envía; el comentario está siempre a la vista.
- `Composer`: Mensaje o Tarea, y arriba cuándo lo va a leer el agente. Los comandos irán como tercer modo, y «Revivir» junto a ese renglón.
- `Sheet` y `Confirm`: desde abajo en el celular. Lo que borra o corta siempre se confirma.
- `Toasts`: lo leído dice dónde quedó, con «Ver» y «Deshacer».

## Textos
Español simple, de usted, corto. Se dice qué pasa y qué hacer. Sin códigos internos: el glosario está en `.ux/standard/users.md`.

## No hacer
- Botones que todavía no hacen nada.
- Color como única señal.
- Más de un botón lleno por recuadro.
- Degradados, vidrio, brillos y mayúsculas espaciadas.
