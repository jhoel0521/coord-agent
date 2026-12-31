//! `coord monitor`: la PC informa sola, haya agentes o no.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sysinfo::System;

use crate::core::pace::Pace;
use crate::http::{self, Client, Failure};
use crate::identity::Context;
use crate::machine::Sampler;
use crate::run::shortened;
use crate::{board, config, login, os, tasks};

/// La herramienta con la que se conecta. Los agentes nunca usan esta credencial.
pub const TOOL: &str = "monitor";
const UNIT: &str = "coord-monitor.service";
const STATE: &str = "monitor.json";
const NOT_AVAILABLE: &str = "El monitor todavía no está disponible en este sistema";
const HOW_TO_START: &str = "Para activarlo: coord monitor install";

/// Lo que el servicio deja escrito para `status`.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct State {
    /// Segundos desde 1970 del último envío.
    sent_at: Option<i64>,
    /// El tablero rechazó la credencial.
    rejected: bool,
}

pub fn install() -> i32 {
    finish(Context::real().and_then(|ctx| install_in(&ctx)))
}

pub fn remove() -> i32 {
    finish(Context::real().and_then(|ctx| remove_in(&ctx)))
}

pub fn status() -> i32 {
    finish(Context::real().and_then(|ctx| status_in(&ctx)))
}

fn finish(result: Result<String>) -> i32 {
    match result {
        Ok(text) => {
            println!("{text}");
            0
        }
        Err(error) => {
            eprintln!("{error:#}");
            1
        }
    }
}

/// `systemctl --user`, callado.
fn systemctl(args: &[&str]) -> bool {
    Command::new("systemctl")
        .arg("--user")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn available() -> Result<()> {
    if !cfg!(target_os = "linux") {
        bail!(NOT_AVAILABLE);
    }
    if !systemctl(&["show-environment"]) {
        bail!("{NOT_AVAILABLE}: hace falta systemd con servicios de usuario");
    }
    Ok(())
}

fn unit_file(ctx: &Context) -> Result<PathBuf> {
    let config = match ctx.var("XDG_CONFIG_HOME") {
        Some(dir) => PathBuf::from(dir),
        None => std::env::home_dir().context("No se encontró su carpeta personal")?.join(".config"),
    };
    Ok(config.join("systemd/user").join(UNIT))
}

/// Un texto entre comillas para el archivo del servicio.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%"))
}

fn unit(program: &str, home: Option<&str>) -> String {
    let home = home.map(|h| format!("Environment={}\n", quoted(&format!("COORD_HOME={h}")))).unwrap_or_default();
    // En `ExecStart` el signo $ también se interpreta.
    let program = quoted(program).replace('$', "$$");
    format!(
        "[Unit]\nDescription=Monitor de coord\n\n[Service]\n{home}ExecStart={program} monitor run\nRestart=on-failure\nRestartSec=30\n\n[Install]\nWantedBy=default.target\n"
    )
}

fn install_in(ctx: &Context) -> Result<String> {
    available()?;
    let file = unit_file(ctx)?;
    let Some(url) = config::load_in(&ctx.home)?.url else {
        bail!("Esta PC no está conectada. Corra primero: coord login <dirección del tablero>");
    };
    login::login(ctx, &url, Some(TOOL), &mut std::io::stdout(), &os::open_browser)?;

    let program = std::env::current_exe().context("No se encontró el programa coord")?;
    let dir = file.parent().context("La carpeta de los servicios no es válida")?;
    fs::create_dir_all(dir)
        .and_then(|_| {
            fs::write(&file, unit(&program.to_string_lossy(), ctx.var("COORD_HOME").as_deref()))
        })
        .with_context(|| format!("No se pudo escribir {}", file.display()))?;
    forget_state(ctx);
    // `restart` y no `start`: si ya corría, toma la credencial y el programa nuevos.
    if !(systemctl(&["daemon-reload"]) && systemctl(&["enable", UNIT]) && systemctl(&["restart", UNIT])) {
        take_out(&file);
        bail!("No se pudo activar el servicio. No quedó nada instalado; vea: systemctl --user status");
    }
    Ok("Monitor activo: esta PC informa sola cada 5 minutos. Para quitarlo: coord monitor remove".into())
}

fn take_out(file: &Path) {
    systemctl(&["disable", "--now", UNIT]);
    let _ = fs::remove_file(file);
    systemctl(&["daemon-reload"]);
}

fn remove_in(ctx: &Context) -> Result<String> {
    if !cfg!(target_os = "linux") {
        bail!(NOT_AVAILABLE);
    }
    take_out(&unit_file(ctx)?);
    let told = http::authorized(&ctx.home, Some(TOOL), "/api/v1/monitor/remove", Some(&json!({})))
        .and_then(http::accepted);
    let mut config = config::load_in(&ctx.home)?;
    let connected = config.credentials.remove(TOOL).is_some();
    if connected {
        config::save_in(&ctx.home, &config)?;
    }
    forget_state(ctx);
    Ok(match told {
        // Un 401 dice que ya no estaba conectado.
        Ok(_) | Err(Failure::Rejected { status: 401, .. }) => "Monitor quitado de esta PC.".into(),
        Err(_) if !connected => "Monitor quitado de esta PC.".into(),
        Err(_) => "Monitor quitado de esta PC, pero el tablero no respondió. Falta quitarlo en el tablero: Ajustes, Monitor de la PC.".into(),
    })
}

fn status_in(ctx: &Context) -> Result<String> {
    if !cfg!(target_os = "linux") {
        bail!(NOT_AVAILABLE);
    }
    if !unit_file(ctx)?.exists() {
        return Ok(format!("Monitor apagado. {HOW_TO_START}"));
    }
    let state = read_state(ctx);
    if state.rejected || !config::load_in(&ctx.home)?.credentials.contains_key(TOOL) {
        return Ok(format!("El tablero ya no acepta el monitor de esta PC. {HOW_TO_START}"));
    }
    let sent = match state.sent_at {
        Some(at) => format!("último envío a las {}", board::local_time(at)),
        None => "todavía no envió datos".into(),
    };
    Ok(if systemctl(&["is-active", UNIT]) {
        format!("Monitor activo, {sent}.")
    } else {
        format!("Monitor detenido, {sent}. {HOW_TO_START}")
    })
}

fn read_state(ctx: &Context) -> State {
    let text = fs::read_to_string(ctx.home.join(STATE)).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

fn write_state(ctx: &Context, state: &State) {
    // Si no se puede escribir, solo `status` se entera menos.
    let _ = config::write(&ctx.home, STATE, state);
}

fn forget_state(ctx: &Context) {
    let _ = fs::remove_file(ctx.home.join(STATE));
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Lo que corre el servicio. Termina bien si la credencial no sirve, para que no lo reinicien.
pub fn run() -> i32 {
    let ctx = match Context::real() {
        Ok(ctx) => ctx,
        Err(error) => {
            eprintln!("{error:#}");
            return 1;
        }
    };
    let tick = shortened("COORD_MONITOR_MS", 5000);
    let mut pace = Pace::new(tick.as_millis() as u64 * 60);
    let mut state = State::default();
    let mut connection: Option<(String, Client)> = None;
    loop {
        let start = Instant::now();
        let (url, token) = match http::credential_in(&ctx.home, Some(TOOL)) {
            Ok(found) => found,
            Err(_) => return rejected(&ctx, state),
        };
        let (_, client) = match connection.take() {
            Some(same) if same.0 == url => connection.insert(same),
            _ => connection.insert((url.clone(), Client::for_url(&url, Duration::from_secs(10)))),
        };
        let send = pace.due(now_ms());
        let body = if send { measure(&ctx.home) } else { json!({}) };
        let reply = client.send(&url, "/api/v1/monitor", Some(&token), Some(&body)).and_then(http::accepted);
        let wait = match reply {
            Ok(reply) => {
                pace.succeeded(send, now_ms(), reply["live"] == true);
                let now = (now_ms() / 1000) as i64;
                // Con alguien mirando se manda cada 5 segundos: se anota una vez por minuto.
                if send && state.sent_at.is_none_or(|at| (now - at).abs() >= 60) {
                    state.sent_at = Some(now);
                    write_state(&ctx, &state);
                }
                tick
            }
            Err(Failure::Rejected { status: 401, .. }) => return rejected(&ctx, state),
            Err(_) => {
                pace.failed();
                tick * 6
            }
        };
        thread::sleep(wait.saturating_sub(start.elapsed()));
    }
}

fn rejected(ctx: &Context, mut state: State) -> i32 {
    state.sent_at = state.sent_at.or(read_state(ctx).sent_at);
    state.rejected = true;
    write_state(ctx, &state);
    println!("El tablero ya no acepta el monitor de esta PC. {HOW_TO_START}");
    0
}

/// La PC, su disco y sus programas. Todo sale de dos lecturas separadas por un segundo.
fn measure(home: &Path) -> Value {
    // Se suelta al terminar: guardar la lista de procesos ocuparía memoria todo el día.
    let mut system = System::new().expect("No se puede medir esta PC");
    system.refresh_cpu_usage();
    tasks::refresh(&mut system);
    let (disk, start) = (os::disk_busy_ms(home), Instant::now());
    thread::sleep(Duration::from_secs(1));
    tasks::refresh(&mut system);
    let busy = disk.zip(os::disk_busy_ms(home)).map(|(before, after)| {
        let pct = after.saturating_sub(before) as f64 * 100.0 / start.elapsed().as_millis() as f64;
        (pct.min(100.0) * 10.0).round() / 10.0
    });
    let tasks = tasks::list(&system);
    let mut host = serde_json::to_value(Sampler(system).host()).unwrap_or_default();
    host["disk_free_mb"] = os::disk_free_mb(home).into();
    host["disk_busy_pct"] = busy.into();
    json!({ "host": host, "tasks": tasks })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unit_survives_odd_paths() {
        let text = unit("/casa/con espacio/100%/$x/coord", Some("/otra casa"));
        assert!(text.contains("ExecStart=\"/casa/con espacio/100%%/$$x/coord\" monitor run\n"), "{text}");
        assert!(text.contains("Environment=\"COORD_HOME=/otra casa\"\n"), "{text}");
        assert!(!unit("/coord", None).contains("Environment"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn free_space_matches_df() {
        let dir = std::env::temp_dir();
        let out = Command::new("df").args(["-m", "--output=avail"]).arg(&dir).output().unwrap();
        let df: u64 = String::from_utf8_lossy(&out.stdout).lines().nth(1).unwrap().trim().parse().unwrap();
        let ours = os::disk_free_mb(&dir).unwrap();
        assert!(ours.abs_diff(df) < 500, "{ours} y {df}");
        assert_eq!(os::disk_free_mb(Path::new("/no-existe")), None);
    }

    #[test]
    fn measures_without_arguments() {
        let body = measure(&std::env::temp_dir());
        assert!(body["host"]["ram_total_mb"].as_u64().unwrap() > 0);
        assert!(body["host"].as_object().unwrap().contains_key("disk_busy_pct"));
        let tasks = body["tasks"].as_array().unwrap();
        assert!((1..=40).contains(&tasks.len()), "{body}");
        for task in tasks {
            let keys: Vec<_> = task.as_object().unwrap().keys().map(String::as_str).collect();
            assert_eq!(keys.len(), 5, "{keys:?}");
            assert!(!task["name"].as_str().unwrap().contains(['/', '\\']), "{task}");
        }
    }
}
