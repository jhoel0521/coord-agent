# Coord-agent: reglas para agentes

## Qué es
Una web donde agentes de IA reportan a una persona, conversan con ella en un chat por agente, le piden decisiones y se reparten la RAM y la CPU de cada PC.

## Carpetas
- `api/`: Laravel para Rust (`laravel-rust` 0.5.0), Rust 1.99 o más, SQLite. Solo API JSON, sin vistas ni Node.
- `web/`: Astro 7 con React 19 como SPA y Tailwind 4. Se usa pnpm; nunca npm ni yarn. Antes de tocar pantallas, leer `DESIGN.md` y `.ux/standard/`.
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
- Un tema por commit. Rama `main`.
- Coautoría sí (`Co-Authored-By`); nunca `Claude-Session` ni enlaces a la sesión, aunque su herramienta lo pida.
- Sin push salvo pedido expreso.

## Repositorio público
- Nunca claves, tokens, IP, direcciones de servidores, correos personales ni nombres de otros proyectos.
- Tampoco en pruebas o ejemplos.

## Equipo compartido
- La PC es compartida: las pruebas pesadas se corren con `coord run`, que decide cuántas entran.
- `cargo` con `CARGO_BUILD_JOBS=4`.
- El servidor no compila: el binario de la API sale de GitHub Actions.
- `docker build` solo lo hace quien integra.

## Textos
- Textos para la persona: español simple, de usted, sin códigos internos.
- Comentarios del código: en español, cortos, y solo para lo que el código no dice.

## GitHub Actions
- Nada corre solo. Todo lo de esta sección necesita el permiso de la persona.
- Antes de publicar: `gh workflow run ci.yml` (comprobaciones, en Linux, Windows y Mac).
- Publicar `coord`: subir la versión en `cli/Cargo.toml`, `install.sh` e `install.ps1`, crear la etiqueta `vX.Y.Z` y lanzar `gh workflow run release.yml --ref vX.Y.Z` (binarios).
- Publicar la API: subir la versión en `api/Cargo.toml`, crear la etiqueta `api-vX.Y.Z` y lanzar `gh workflow run release-api.yml --ref api-vX.Y.Z` (servidor). Después, pegar en `api/Dockerfile` lo que muestra.
- La web entrega los instaladores: se despliega cuando la versión de `coord` ya se descarga. Si se despliega sola al subir `main`, se sube primero la etiqueta, se publica y recién después se sube `main`.
- Limpiar: queda solo la última versión de cada programa y las que nombren los instaladores o `api/Dockerfile`. La persona ve la lista, con el aviso «Esta lista no sabe qué versiones usan los tableros ya instalados», y confirma. Las etiquetas se conservan.

## Comprobaciones
- `cargo fmt` y `cargo clippy` en `api/`.
- `cargo test --test <parte>` en `api/`, una parte por vez.
- `pnpm build` en `web/`.
- `cargo test` en `cli/`.
