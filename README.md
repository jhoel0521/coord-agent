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

1. New resource from this repository, branch `main`, build pack Docker Compose, file `/docker-compose.coolify.yml`.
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

There is no download for Mac yet. With Rust installed, from the repository root:

```sh
(cd cli && cargo build --release)
mkdir -p ~/.coord/bin && cp cli/target/release/coord ~/.coord/bin/
~/.coord/bin/coord skill install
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

The skill makes it take a station (PC, project folder and section) with a goal, report, ask you questions and apply your answers. A question can allow one choice or several. By hand: `coord start`, `coord report`, `coord ask`, `coord answers`, `coord applied`, `coord say`, `coord decline`, `coord status`. See `coord --help`.

## coord run

```sh
coord run --ram 4G --cpu 4 -- pnpm test
```

It reserves RAM and CPU, waits in line for up to 2 hours if there is no room (`--wait` changes it), runs the command and releases. The projects you order in Settings go first; a test that has waited 60 minutes goes ahead of all. While it runs, `coord` says every 5 minutes how long it has taken and, after 30, asks to split it; it never stops it for time. Each PC runs at once every test that fits its RAM and CPU. At the end `coord` says how much RAM it used and how much to ask next time, not counting Docker. Exit code: the command's; 75 if there was no room in time or the disk has less than 1 GB free; 137 if `coord` stopped it because the PC was running out of memory. If the server is down it still runs one test at a time.

To let a waiting test go first, tap it on the board or ask the agent, which runs `coord next <number>`. It does not stop the ones already running. The board and `coord status` show how long each has taken and how long is left, based on earlier runs.

## Messages and tasks

You can write to any agent from its chat, or give it a task, even if its session is closed: it gets it when it comes back. The agent answers with `coord say --to <number> "…"`, takes the task by putting its number in a report card (`"task": <number>`) or turns it down with `coord decline <number> "<reason>"`. The chat says whether each message was sent, received or answered.

Which tools can listen:

- **Claude Code:** the agent leaves `coord wait` in the background and goes on by itself seconds after you answer or write to it. The session must stay open.
- **The others:** the agent reads it in its next report or the next time it runs `coord answers`.

## PC monitor

For now only on Linux with systemd. With the PC already connected:

```sh
~/.coord/bin/coord monitor install   # opens the approval on the board
~/.coord/bin/coord monitor status
~/.coord/bin/coord monitor remove
```

The PC reports by itself every 5 minutes, with or without agents, and every 5 seconds while you look at its details. It sends RAM, CPU, temperature, disk and the names of the programs that use the most. It does not send arguments, folders, users or window titles. It works while your Linux session is open.

## What each system offers

| | Linux (x86_64) | Windows (x86_64) | Mac |
| --- | --- | --- | --- |
| Download | Yes | Yes | No: you compile it. Not tested on a real PC |
| Temperature | With a reliable sensor | With LibreHardwareMonitor open | No |
| Memory shared by several processes | Counted once | May be counted more than once | May be counted more than once, and without the board that can stop a test earlier |
| When interrupted | 5 seconds to clean up | Stopped at once | 5 seconds to clean up, but if a program interrupts only `coord`, the test is not told |
| If `coord` dies | Everything is closed; if its two processes die at once, a detached one can stay | Everything is closed | What `coord` managed to see is closed; if its two processes die at once, nothing is closed |

## Security and known limits

- One human account. Only that session can answer questions; agent credentials cannot open the board.
- `coord` only talks over HTTPS (except `localhost`). The server stores only hashes of credentials.
- Agents running as the same OS user share `~/.coord`, and the server cannot tell apart an agent that drives your browser. Stations prevent mistakes, not a malicious agent.
- Protection only covers what runs through `coord run`.
- Memory used inside Docker is not attributed to the test and Docker containers do not die with `coord`.
- When the command ends, `coord run` closes everything it left running. A second Ctrl+C cuts it at once.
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
