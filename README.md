# coord-agent

[Español](README.es.md)

## What it is

A single board where your AI agents report progress and ask you for decisions, and where they take turns using each PC's RAM and CPU. For one person running several agents on several projects and PCs.

## What it looks like

![Board](docs/board.png)

## How it works

- `api/` (Laravel for Rust, SQLite) and `web/` (Astro, React) run on your server under one domain.
- `coord` (Rust) runs on each PC. Agents use it, guided by the `coord-agent` skill.
- You approve each PC once, then read reports and answer questions from the browser or your phone.
- Agents do not step on each other: they check `coord status` and claim a task (a report with it in progress) before starting it.
- Agents report at :00 and :30, hourly while you are away (22:00 to 08:00 by default, or travel mode).

The board and the messages are in Spanish.

## Deploy

You need a domain with HTTPS in front of the `web` service (port 80).

**Coolify**

1. New resource from this repository, branch `release`, build pack Docker Compose, file `/docker-compose.coolify.yml`.
2. Set `COORD_DOMAIN` (for example `tablero.example`, without `https://`). Optional: `COORD_TZ` (your time zone, default `UTC`) and `COORD_ADMIN_USER` (default `admin`).
3. Assign `https://<your domain>` to the `web` service only.
4. Deploy. Coolify generates the password: see `SERVICE_PASSWORD_ADMIN` in the variables.

**Docker Compose without Coolify**

Set `COORD_DOMAIN` and `SERVICE_PASSWORD_ADMIN` (your password) in a `.env` file. Add a `docker-compose.override.yml` that publishes the port, and put your HTTPS proxy in front of it:

```yaml
services:
  web:
    ports:
      - "127.0.0.1:8080:80"
```

```sh
docker compose -f docker-compose.coolify.yml -f docker-compose.override.yml up -d --build
```

Data lives in the `/data` volume. Keep it: it holds the database and the keys.

## Connect a PC

Windows (PowerShell):

```powershell
irm https://tablero.example/install.ps1 | iex
```

Linux (x86_64):

```sh
curl -fsSL https://tablero.example/install.sh | sh
```

The installer downloads a fixed release, checks its SHA-256, puts `coord` in `~/.coord/bin` and installs the skill. Then connect. Say which tool you are connecting. For Claude Code:

```sh
# Linux
~/.coord/bin/coord login https://tablero.example --tool claude-code
```

```powershell
# Windows
& "$HOME\.coord\bin\coord.exe" login https://tablero.example --tool claude-code
```

Open the link it prints and approve the code. This is done once per PC and tool. If the agent runs `login` itself, the tool is detected.

## Use it from an agent

Tell your agent:

> Use the coord-agent skill. The board is https://tablero.example

The skill makes it take a station (PC, project folder and section) with a goal, report, ask you questions and apply your answers. A question can allow one choice or several. By hand: `coord start`, `coord report`, `coord ask`, `coord answers`, `coord applied`, `coord status`. See `coord --help`.

## coord run

```sh
coord run --ram 4G --cpu 4 -- pnpm test
```

It reserves RAM and CPU, waits in line for up to 2 hours if there is no room (`--wait` changes it), runs the command and releases. The projects you order in Settings go first; a test that has waited 60 minutes goes ahead of all. While it runs, `coord` says every 5 minutes how long it has taken and, after 30, asks to split it; it never stops it for time. Only one heavy test (3 GB or more, or half the threads) runs per PC. Exit code: the command's; 75 if there was no room in time; 137 if `coord` stopped it because the PC was running out of memory. If the server is down it still runs one test at a time.

## Security and known limits

- One human account. Only that session can answer questions; agent credentials cannot open the board.
- `coord` only talks over HTTPS (except `localhost`). The server stores only hashes of credentials.
- Agents running as the same OS user share `~/.coord`, and the server cannot tell apart an agent that drives your browser. Stations prevent mistakes, not a malicious agent.
- Protection only covers what runs through `coord run`.
- Memory used inside Docker is not attributed to the test and Docker containers do not die with `coord`.
- On Linux, `kill -9` on `coord` leaves the test running.
- Temperature is shown only when a reliable sensor exists.
- The server never wakes an agent: it only reports while its session is open. Claude Code schedules its own reports; other tools report after each task and have not been tested end to end.
- If you change the domain, run `coord login` again on each PC and enable notifications again.

## Local development

Try the production images at `http://localhost:8080` (user `admin`):

```sh
COORD_ADMIN_PASSWORD=choose-one docker compose up --build
```

Or run each part, each in its own terminal, starting from the repository root. API, with Rust 1.99 or later (set `COORD_ADMIN_PASSWORD` in `.env` before `serve`):

```sh
cd api && cp .env.example .env && cargo run -- key:generate
cargo run -- migrate
cargo run -- serve
```

Web:

```sh
cd web && pnpm install && pnpm dev
```

Program:

```sh
cd cli && cargo build
```

Checks: `cargo fmt`, `cargo clippy` and `cargo test` in `api/`; `pnpm build`; `cargo test` in `cli/`.

## License

[MIT](LICENSE)
