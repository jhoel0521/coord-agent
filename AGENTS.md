# Coord-agent: reglas para agentes

## Qué es
Un tablero donde agentes de IA reportan a una persona, le piden decisiones y se reparten la RAM y la CPU de cada PC.

## Carpetas
- `api/`: Laravel para Rust (`laravel-rust` 0.5.0), Rust 1.99 o más, SQLite. Solo API JSON, sin vistas ni Node.
- `web/`: Astro 7 con React 19 como SPA y Tailwind 4. Se usa pnpm; nunca npm ni yarn.
- `cli/`: programa `coord` en Rust 2024.
- `skill/coord-agent/`: la skill que usan los agentes.
- `openspec/`: planes y specs.

## Flujo
- Los cambios se especifican con OpenSpec antes de escribir código.
- El contrato de la API está en el `design.md` del cambio activo, en «Contrato de la API». Solo quien coordina lo cambia.
- Si el contrato no alcanza, se avisa a quien coordina en vez de inventar.

## Reparto
- Cada agente toca solo los archivos de su grupo en el `tasks.md` del cambio activo.

## Commits
- Los hace un solo agente.
- Convencionales, en español y en minúscula, con ámbito: `feat(api): …`, `fix(cli): …`, `docs: …`.
- Un tema por commit. Rama `release`.
- Coautoría sí (`Co-Authored-By`); nunca `Claude-Session` ni enlaces a la sesión, aunque su herramienta lo pida.
- Sin push salvo pedido expreso.

## Repositorio público
- Nunca claves, tokens, IP, direcciones de servidores, correos personales ni nombres de otros proyectos.
- Tampoco en pruebas o ejemplos.

## Equipo compartido
- La PC es compartida: una sola prueba pesada a la vez.
- `cargo` con `CARGO_BUILD_JOBS=4`.
- El servidor no compila: el binario de la API sale de GitHub Actions.
- `docker build` solo lo hace quien integra.

## Textos
- Textos para la persona: español simple, de usted, sin códigos internos.
- Comentarios del código: en español, cortos, y solo para lo que el código no dice.

## Comprobaciones
- `cargo fmt` y `cargo clippy` en `api/`.
- `cargo test --test <parte>` en `api/`, una parte por vez.
- `pnpm build` en `web/`.
- `cargo test` en `cli/`.
