---
name: Coord
description: Todos sus agentes, un solo tablero
colors:
  bg: "#f4f7fb"
  bg-dark: "#080c16"
  surface: "#ffffff"
  surface-dark: "#101624"
  raised: "#eaeff7"
  raised-dark: "#1a2233"
  line: "#7a8699"
  line-dark: "#6b7890"
  hairline: "#d5dde8"
  hairline-dark: "#263043"
  ink: "#0b0f19"
  ink-dark: "#eef2f9"
  muted: "#4f5b6e"
  muted-dark: "#a3afc2"
  accent: "#0b6b85"
  accent-dark: "#00d2ff"
  on-accent: "#ffffff"
  on-accent-dark: "#080c16"
  ok: "#176b3a"
  ok-dark: "#4ade80"
  warn: "#8a4b00"
  warn-dark: "#fbbf24"
  danger: "#b4232c"
  danger-dark: "#ff8a8a"
  info: "#4648c8"
  info-dark: "#a5a8ff"
typography:
  title:
    fontFamily: "Geist Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "20px"
    fontWeight: 600
    lineHeight: 1.3
  heading:
    fontFamily: "Geist Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "16px"
    fontWeight: 600
    lineHeight: 1.4
  body:
    fontFamily: "Geist Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.5
  label:
    fontFamily: "Geist Variable, ui-sans-serif, system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 500
    lineHeight: 1.4
  data:
    fontFamily: "Geist Mono Variable, ui-monospace, monospace"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.4
rounded:
  sm: "4px"
  md: "8px"
  lg: "12px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "24px"
  2xl: "32px"
---

# Design System: Coord

## Overview

**Creative North Star: "Enjambre en formación"**

Muchos agentes avanzan en orden detrás de una sola dirección. El símbolo lo cuenta con flechas; el tablero, con calma: superficies planas, texto legible y un solo color que llama a la persona.

Los valores de color, letra y radios viven en `web/src/tokens.css`. Los tamaños y espacios de este documento son la guía para las pantallas, que todavía no existen.

### Logo

| Archivo | Uso |
| --- | --- |
| `brand/logo.svg` | Símbolo y nombre. Cambia solo entre claro y oscuro |
| `brand/simbolo.svg` | Símbolo solo, desde 32 px. También cambia solo |
| `brand/simbolo-mono.svg` | Un solo color. Toma el `color` del texto si se inserta dentro del HTML |
| `web/public/icons/` | Favicon, íconos de la aplicación y aviso de Android |

- **Cinco flechas desde 32 px; tres por debajo.** A 16 px las cinco se empastan. `favicon.svg` y `badge-96.png` ya usan la versión de tres.
- La flecha que guía lleva el acento; las demás, la tinta. En un solo color, todas van iguales.
- Las flechas apuntan siempre a la derecha.
- Alrededor se deja libre, como mínimo, el alto de una flecha.
- El logo con nombre no baja de 32 px de alto.
- `logo.svg` y `simbolo.svg` siguen el modo del sistema y se insertan con `<img>`: pegados en el HTML, sus estilos afectan a toda la página. Si el fondo es fijo, use `simbolo-mono.svg` dentro del HTML.

## Colors

| Token | Claro | Oscuro | Uso |
| --- | --- | --- | --- |
| `--color-bg` | `#F4F7FB` | `#080C16` | Fondo de la página |
| `--color-surface` | `#FFFFFF` | `#101624` | Tarjetas y paneles |
| `--color-raised` | `#EAEFF7` | `#1A2233` | Menús, selección y pistas de barras |
| `--color-line` | `#7A8699` | `#6B7890` | Bordes de campos y botones |
| `--color-hairline` | `#D5DDE8` | `#263043` | Bordes de tarjetas y paneles, y separadores |
| `--color-ink` | `#0B0F19` | `#EEF2F9` | Texto principal y barras de avance |
| `--color-muted` | `#4F5B6E` | `#A3AFC2` | Texto secundario |
| `--color-accent` | `#0B6B85` | `#00D2FF` | Solo lo que necesita a la persona |
| `--color-on-accent` | `#FFFFFF` | `#080C16` | Texto sobre el acento |
| `--color-ok` | `#176B3A` | `#4ADE80` | Terminado, con cupo |
| `--color-warn` | `#8A4B00` | `#FBBF24` | En espera, atrasado |
| `--color-danger` | `#B4232C` | `#FF8A8A` | Cortado, falló, sin RAM |
| `--color-info` | `#4648C8` | `#A5A8FF` | En marcha, dato neutro |

**La regla del acento.** El cian aparece solo donde la persona tiene que actuar: una decisión sin responder, algo importante sin leer o el botón que responde. No se usa en barras de avance, enlaces comunes ni adornos.

**La regla del estado.** Cada estado lleva ícono y palabra, además del color: «En marcha», «En espera», «Terminado», «Atrasado», «Cortado». Va sobre un fondo suave de su mismo color (12 %) y sin borde.

Los textos y estados llegan a 4,5:1, y los bordes de campos y botones a 3:1, sobre `bg`, `surface` y `raised`, en los dos modos. Los de tarjetas y separadores son suaves a propósito: ordenan sin competir con el contenido. El cian claro `#00D2FF` no se usa sobre fondo claro porque casi no se ve.

## Typography

Geist para todo y Geist Mono para datos y comandos. Paquetes: `@fontsource-variable/geist` y `@fontsource-variable/geist-mono`.

- **Title** (600, 20 px): nombre de la pantalla.
- **Heading** (600, 16 px): bloques y la pregunta de una decisión.
- **Body** (400, 14 px): contenido. En campos de texto del celular, 16 px para que el navegador no acerque la pantalla.
- **Label** (500, 12 px): datos de apoyo. Es el tamaño mínimo.
- **Data** (Geist Mono, 13 px): comandos, ramas y códigos.

Horas, GB y contadores usan `tabular-nums`, para que no salten al actualizarse. Los títulos van en minúscula normal, no en mayúsculas sostenidas.

## Layout

- Base de 4 px: 4, 8, 12, 16, 24 y 32.
- Dentro de una tarjeta, 12 px; entre tarjetas, 8 px; entre bloques, 24 px.
- Margen de la página: 16 px en el celular y 24 px en la computadora.
- Todo cabe a 360 px, sin desplazarse de costado. Las tres columnas se apilan en el celular.
- Lo que se toca mide al menos 44 px de alto en el celular.

## Elevation & Depth

Sin sombras en el contenido. La profundidad sale de `bg`, `surface` y `raised`, con borde de 1 px. Solo menús y diálogos pueden llevar una sombra suave.

## Shapes

- `--radius-sm` (4 px): etiquetas y barras.
- `--radius-md` (8 px): botones, campos y tarjetas.
- `--radius-lg` (12 px): diálogos y paneles grandes.

## Do's and Don'ts

### Do:

- **Do** poner primero lo que espera una respuesta.
- **Do** mostrar el motivo junto al estado: «En espera: faltan 2 GB».
- **Do** marcar el foco del teclado con un borde de 2 px en `--color-ink`.

### Don't:

- **Don't** agregar un segundo color de acento ni usar violeta como adorno.
- **Don't** usar degradados, brillos, esquinas de visor ni redes de puntos.
- **Don't** girar, estirar, contornear ni recolorear el símbolo.
- **Don't** agregar lemas al logo.

## Acceptance

Una pantalla se publica solo si cumple todo esto.

1. **Un eje.** Cada pantalla tiene uno solo: todo centrado (entrada, aprobación, vacíos) o todo al mismo borde izquierdo (tablero, decisiones, ajustes). Los bordes de los bloques coinciden, con 1 px de tolerancia. No se mezclan un logo a la izquierda y un botón al centro.
2. **Solo componentes.** Botones, campos, selectores, pestañas, diálogos y menús salen de `web/src/components/`. Ninguna pantalla usa `<button>`, `<input>`, `<select>` ni `<textarea>` sueltos.
3. **Todos los estados.** Cada control tiene normal, al pasar, foco, presionado, deshabilitado, cargando y error. Cada pantalla tiene cargando, vacía, con error y con textos largos.
4. **Una escala.** Espacios de 4, 8, 12, 16, 24, 32 y 48 px. Letra de 12, 14, 16, 20 y 24 px. Nada en el medio.
5. **Jerarquía.** En tres segundos se sabe qué pantalla es, qué es lo más importante y qué se puede hacer. Una sola acción principal por bloque.
6. **Contraste.** 4,5:1 en textos y 3:1 en íconos y en bordes de campos y botones, en claro y en oscuro. Tarjetas y separadores usan `--color-hairline`.
7. **360, 768 y 1440 px.** Sin desplazarse de costado y sin texto cortado ni encimado.
8. **Sin ruido.** Ningún botón queda suelto entre bloques: va en la cabecera de lo que afecta. Lo que ya dice el grupo no se repite en cada fila. No hay cajas dentro de cajas.
9. **Impeccable.** `detect` sin hallazgos, y `critique` y `audit` sin hallazgos P0 ni P1 abiertos.

### Entrada

Una columna de 360 px, centrada en la página, con todo sobre el mismo eje: símbolo y nombre, una frase, usuario, contraseña y botón, los tres del mismo ancho. La contraseña se puede ver y ocultar. El error dice qué pasó y aparece junto a los campos sin mover el botón de lugar. Entra con la tecla Enter.

### Cabecera

Tres pestañas: Tablero, Decisiones y Ajustes. «Salir» está dentro de Ajustes. Los filtros aparecen solo donde filtran algo. La línea de la pestaña activa mide lo mismo que su texto y empieza en el borde de la página.

### Tablero

- La barra del proyecto y las de sus agentes empiezan y terminan en la misma columna, para comparar de un vistazo.
- «Marcar todo como leído» va en la cabecera de «Necesita de usted», y «Marcar leídas», en la de cada proyecto.
- Marcar una tarjeta es un botón de ícono, con nombre accesible y aviso al pasar. La palabra no se repite en cada tarjeta.
- La tarjeta dice su sección. La PC y la herramienta se agregan solo si dos agentes del proyecto usan la misma sección.
- En el celular, las tareas de cada proyecto empiezan plegadas en una fila con sus cantidades y se abren al tocar. Así se ve primero el avance de todos.

### Decisiones

- Tocar una opción responde. La recomendada se distingue con borde y fondo suave del acento y la palabra «Recomendada», no con un bloque macizo.
- Si la pregunta admite varias, las opciones son casillas y se responde con «Enviar respuesta».
- «Urgente» se ve igual aquí y en el tablero.

### Ajustes

Una pantalla, no una ventana, con el mismo ancho y borde que el tablero. Secciones: Disponibilidad, Avisos, Orden de la cola, PCs y Sesión. En la computadora, a la izquierda el nombre y para qué sirve, y a la derecha los controles; en el celular, uno debajo del otro.

### Aprobación

Una sola tarjeta de 360 px sobre el eje de la página: arriba el código y debajo los datos en filas, con el nombre a la izquierda y el valor a la derecha. Si hay un aviso, va antes de los botones.
