//! `coord run`: reservar, correr y liberar.

use std::ffi::OsStr;
use std::fmt::Display;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::core::wait::{self, Facts, MARGIN_MB, Need, Step, Wait};
use crate::core::watch::{self, LOW_MB, NOTICE_MIN, Watch};
use crate::core::space::{self, Space};
use crate::core::{Reply, State, summary};
use crate::http::{self, Failure};
use crate::lock::Lock;
use crate::machine::{Host, Sampler};
use crate::os::{self, Interrupt, Tie};
use crate::{RunArgs, config, identity};

const TICK: Duration = Duration::from_millis(50);

/// A la salida de error, para no mezclarse con la del comando.
fn say(text: impl Display) {
    // Sin `eprintln!`, que entra en pánico si la herramienta cerró la tubería.
    let _ = writeln!(std::io::stderr(), "coord: {text}");
}

/// Un tiempo que las pruebas pueden acortar.
pub fn shortened(name: &str, ms: u64) -> Duration {
    let test = cfg!(debug_assertions)
        .then(|| std::env::var(name).ok()?.parse().ok())
        .flatten();
    Duration::from_millis(test.unwrap_or(ms))
}

/// Cada cuánto se mide y se late.
fn interval() -> Duration {
    shortened("COORD_BEAT_MS", 5000)
}

/// La respuesta del tablero, como la entiende `core`.
fn understand(reply: Result<Value, Failure>) -> Reply {
    match reply {
        Ok(reply) => Reply::State(state(&reply)),
        Err(Failure::Rejected { status, message }) => Reply::Rejected { status, message },
        Err(Failure::Offline) => Reply::Failed,
    }
}

fn state(reply: &Value) -> State {
    State {
        status: reply["status"].as_str().unwrap_or_default().into(),
        reason: reply["reason"].as_str().map(String::from),
        position: reply["position"].as_u64(),
        waiting: reply["waiting"].as_u64(),
        kill: reply["kill"] == true,
    }
}

/// Los latidos van en otro hilo: un tablero que no contesta no frena ni el corte ni la salida.
struct Beats {
    send: Sender<(String, Value, Duration)>,
    replies: Receiver<Reply>,
    busy: bool,
}

impl Beats {
    fn new() -> Self {
        let (send, requests) = channel::<(String, Value, Duration)>();
        let (answer, replies) = channel();
        thread::spawn(move || {
            for (path, body, timeout) in requests {
                if answer.send(understand(http::post_within(&path, &body, timeout))).is_err() {
                    break;
                }
            }
        });
        Beats { send, replies, busy: false }
    }

    /// No encima uno sobre otro.
    fn beat(&mut self, id: &str, used_mb: u64, host: &Host) {
        if self.busy {
            return;
        }
        let timeout = Duration::from_secs(if host.ram_free_mb < LOW_MB { 2 } else { 5 });
        let body = json!({ "used_mb": used_mb, "host": host });
        self.busy = self.send.send((format!("/api/v1/leases/{id}/beat"), body, timeout)).is_ok();
    }

    fn reply(&mut self) -> Option<Reply> {
        let reply = self.replies.try_recv().ok();
        self.busy &= reply.is_none();
        reply
    }
}

/// Devuelve cuánta RAM conviene pedir la próxima vez, si el tablero lo sabe.
fn end(lease: Option<&str>, outcome: &str, exit_code: Option<i32>, peak_mb: u64) -> Option<u64> {
    let id = lease?;
    let mut body = json!({ "outcome": outcome });
    if let Some(code) = exit_code {
        body["exit_code"] = code.into();
    }
    if peak_mb > 0 {
        body["peak_mb"] = peak_mb.into();
    }
    let timeout = Duration::from_secs(if outcome == "finished" { 10 } else { 2 });
    // Sin respuesta, la reserva vence sola.
    let reply = http::post_within(&format!("/api/v1/leases/{id}/end"), &body, timeout).ok()?;
    reply["suggested_mb"].as_u64()
}

struct Reserved {
    id: String,
    state: State,
}

/// `Ok(None)`: se corre sin servidor. `Err`: código con el que hay que terminar.
fn reserve(args: &RunArgs, host: &Host) -> Result<Option<Reserved>, i32> {
    let who = match identity::current() {
        Ok(who) => who,
        Err(e) => {
            say(format!("{e:#}"));
            return Ok(None);
        }
    };
    let short = |text: &str| text.chars().take(120).collect::<String>();
    let command: Vec<_> = args.command.iter().map(|a| a.to_string_lossy()).collect();
    let mut body = json!({
        "who": who,
        "label": short(args.label.as_deref().unwrap_or(&command.join(" "))),
        "ram_mb": args.ram_mb,
        "cpu": args.cpu,
        "command_key": identity::command_key(&args.command),
        "host": host,
    });
    if let Some(sub) = &args.sub {
        body["sub"] = short(sub).into();
    }
    match http::post("/api/v1/leases", &body) {
        Ok(reply) => {
            let id = match &reply["id"] {
                Value::String(id) => id.clone(),
                Value::Number(id) => id.to_string(),
                _ => return Ok(None),
            };
            Ok(Some(Reserved { id, state: state(&reply) }))
        }
        Err(Failure::Rejected { status: 422, message }) => {
            say(format!("no se puede correr: {message}"));
            Err(1)
        }
        Err(Failure::Rejected { status, message }) => {
            explain_rejection(status, &message);
            Ok(None)
        }
        Err(Failure::Offline) => {
            say("el tablero no responde");
            Ok(None)
        }
    }
}

fn explain_rejection(status: u16, message: &str) {
    say(message);
    match status {
        401 if !message.contains("coord login") => say("Corra: coord login <dirección del tablero>"),
        404 | 409 => say("Corra: coord start --section <sección> --goal \"<objetivo>\""),
        _ => {}
    }
}

/// El espacio libre del disco donde se corre. Las pruebas lo simulan.
fn free_space() -> Option<u64> {
    let test = cfg!(debug_assertions)
        .then(|| std::env::var("COORD_SIM_DISK_MB").ok()?.parse().ok())
        .flatten();
    test.or_else(|| os::disk_free_mb(&std::env::current_dir().ok()?))
}

/// Avisa que sigue sin reserva. Lo que no cabe ni con la PC vacía no se espera.
fn go_local(args: &RunArgs, host: &Host) -> Result<(), i32> {
    if args.ram_mb.saturating_add(MARGIN_MB) > host.ram_total_mb {
        say(format!(
            "no se puede correr: pide {} MB y esta PC tiene {} MB, de los que {MARGIN_MB} quedan para el sistema. Pida menos RAM.",
            args.ram_mb, host.ram_total_mb
        ));
        return Err(1);
    }
    say("no se pudo registrar la reserva; en esta PC correrá una sola prueba a la vez");
    Ok(())
}

pub fn run(args: RunArgs) -> i32 {
    let Some(program) = find(&args.command[0]) else {
        say(format!(
            "no se encontró el comando «{}». Revise el nombre y que esté instalado.",
            args.command[0].to_string_lossy()
        ));
        return 127;
    };
    match space::check(free_space()) {
        Space::Enough => {}
        // El trabajador vuelve a pasar por aquí: el aviso lo da el de afuera.
        Space::Little(text) if os::is_worker() => drop(text),
        Space::Little(text) => say(text),
        Space::AlmostNone(text) => {
            say(text);
            return 75;
        }
    }
    if let Some(code) = os::guard() {
        return code;
    }
    let (interrupted, attended) = Interrupt::new();
    if !attended {
        say("no se pudo atender Ctrl+C");
    }
    let lock = config::ensure_dir().and_then(|dir| Ok(Lock::open(&dir, "run.lock")?));
    let mut lock = match lock {
        Ok(lock) => lock,
        Err(e) => {
            say(format!("no se pudo preparar el candado de esta PC: {e:#}"));
            return 1;
        }
    };
    let tie = Tie::new();
    match drive(&args, &program, &interrupted, &tie, &mut lock) {
        Ok(code) | Err(code) => code,
    }
}

fn drive(
    args: &RunArgs,
    program: &Path,
    interrupted: &Interrupt,
    tie: &Tie,
    lock: &mut Lock,
) -> Result<i32, i32> {
    let start = Instant::now();
    let every = interval();
    let mut sampler = Sampler::new();
    let mut host = sampler.host();
    let mut beats = Beats::new();

    let mut lease = None;
    // Lo último que se le dijo a la persona, para escribirlo solo cuando cambia.
    let mut told = String::new();
    let mut tell = |text: String| {
        if told != text {
            say(&text);
            told = text;
        }
    };
    let mut turn;
    match reserve(args, &host)? {
        Some(Reserved { id, state }) => {
            turn = Wait::new(args.ram_mb, args.wait, Some(&id));
            if let wait::Heard::Tell(text) = turn.hear(Reply::State(state)) {
                tell(text);
            }
            lease = Some(id);
        }
        None => {
            turn = Wait::new(args.ram_mb, args.wait, None);
            go_local(args, &host)?;
        }
    }

    // Espera: lugar en el tablero y candado de la PC.
    let mut next = Instant::now() + every;
    loop {
        if interrupted.requested() {
            end(lease.as_deref(), "cancelled", None, 0);
            return Ok(130);
        }
        let locked = match turn.need() {
            Need::Nothing => false,
            Need::Shared => lock.try_shared(),
            Need::Exclusive => lock.try_exclusive(),
        };
        match turn.step(&Facts { locked, free_mb: host.ram_free_mb, elapsed: start.elapsed() }) {
            Step::Run => break,
            Step::Keep(text) => text.into_iter().for_each(&mut tell),
            Step::GiveUp(text) => {
                text.into_iter().for_each(&mut tell);
                say("se venció la espera y el comando no corrió. Vuelva a intentarlo o dé más tiempo con --wait.");
                end(lease.as_deref(), "cancelled", None, 0);
                return Ok(75);
            }
        }
        if Instant::now() >= next {
            host = sampler.host();
            if let Some(id) = &lease {
                let used = tie.used_mb(&mut sampler.0, None);
                beats.beat(id, used, &host);
            }
            // Desde que se terminó de medir, para dar tiempo a la respuesta.
            next = Instant::now() + every;
        }
        match beats.reply().map_or(wait::Heard::Nothing, |reply| turn.hear(reply)) {
            wait::Heard::Nothing => {}
            wait::Heard::Tell(text) => tell(text),
            wait::Heard::Released => {
                say("la persona liberó la reserva; el comando no corrió");
                return Ok(75);
            }
            wait::Heard::GoLocal(rejection) => {
                if let Some((status, message)) = rejection {
                    explain_rejection(status, &message);
                }
                lease = None;
                go_local(args, &host)?;
            }
        }
        thread::sleep(TICK);
    }

    let mut command = Command::new(program);
    command.args(&args.command[1..]);
    let (mut child, mut tree) = match tie.spawn(&mut command) {
        Ok(spawned) => spawned,
        Err(e) => {
            say(format!("no se pudo correr el comando: {e}"));
            end(lease.as_deref(), "cancelled", None, 0);
            return Ok(126);
        }
    };

    // En marcha: medir, latir y cortar si la PC se queda sin RAM.
    let mut watch = Watch::new(args.ram_mb, lease.is_some());
    let mut next = Instant::now() + every;
    let started = Instant::now();
    let notice_every = shortened("COORD_NOTICE_MS", NOTICE_MIN * 60_000).max(TICK);
    loop {
        tree.tick();
        match child.try_wait() {
            Ok(Some(status)) => {
                // El hijo recibe el Ctrl+C a la vez que `coord`, a veces antes.
                thread::sleep(TICK);
                let code = os::exit_code(status);
                if interrupted.requested() {
                    tree.stop(&mut child, interrupted);
                }
                tree.close(&mut child);
                if interrupted.requested() || os::means_interrupted(code) {
                    end(lease.as_deref(), "cancelled", None, watch.peak_mb());
                    return Ok(130);
                }
                let next = end(lease.as_deref(), "finished", Some(code), watch.peak_mb());
                if let Some(text) = summary::text(args.ram_mb, watch.peak_mb(), next) {
                    say(text);
                }
                return Ok(code);
            }
            Ok(None) => {}
            Err(e) => {
                say(format!("no se pudo seguir al comando: {e}"));
                tree.kill(&mut child);
                end(lease.as_deref(), "cancelled", None, watch.peak_mb());
                return Ok(1);
            }
        }
        if interrupted.requested() {
            tree.stop(&mut child, interrupted);
            tree.kill(&mut child);
            end(lease.as_deref(), "cancelled", None, watch.peak_mb());
            return Ok(130);
        }
        if Instant::now() >= next {
            host = sampler.host();
            watch.measured(host.ram_free_mb, tie.used_mb(&mut sampler.0, Some(&tree)));
            if let Some(id) = &lease {
                beats.beat(id, watch.used_mb(), &host);
            }
            next = Instant::now() + every;
        }
        match beats.reply().map_or(watch::Heard::Nothing, |reply| watch.hear(reply)) {
            watch::Heard::Nothing => {}
            watch::Heard::Cut => break,
            watch::Heard::Released => {
                say("la persona liberó la reserva; la prueba sigue sin ella");
                lease = None;
            }
            watch::Heard::Lost(status, message) => {
                explain_rejection(status, &message);
                lease = None;
            }
        }
        if watch.must_cut() {
            break;
        }
        if let Some(text) = watch.notice(started.elapsed(), notice_every) {
            say(text);
        }
        thread::sleep(TICK);
    }

    tree.kill(&mut child);
    say(format!(
        "se cortó la prueba porque la PC quedó casi sin RAM libre: reservó {} MB y usaba {} MB. Pida más RAM o cierre otros programas y vuelva a correrla.",
        args.ram_mb,
        watch.used_mb()
    ));
    end(lease.as_deref(), "killed", None, watch.peak_mb());
    Ok(137)
}

/// Busca el comando como lo haría la terminal: en `PATH` y, en Windows, con `PATHEXT`.
fn find(name: &OsStr) -> Option<PathBuf> {
    // Con carpeta no se busca en `PATH`.
    let dirs = if Path::new(name).components().count() > 1 {
        vec![PathBuf::new()]
    } else {
        std::env::split_paths(&std::env::var_os("PATH")?).collect()
    };
    dirs.iter()
        .flat_map(|dir| os::candidates(dir.join(name)))
        .find(|path| os::runnable(path))
        .and_then(|path| std::path::absolute(path).ok())
}
