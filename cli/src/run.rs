//! `coord run`: reservar, correr y liberar.

use std::ffi::OsStr;
#[cfg(windows)]
use std::ffi::OsString;
use std::fmt::Display;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::http::{self, Failure};
use crate::job::Tie;
use crate::lock::Lock;
use crate::machine::{Host, Sampler};
use crate::{RunArgs, config, identity};

const MARGIN_MB: u64 = 3072;
const HEAVY_MB: u64 = 3072;
const LOW_MB: u64 = 1024;
const TICK: Duration = Duration::from_millis(50);
/// Minutos entre un aviso de avance y el siguiente.
const NOTICE_MIN: u64 = 5;
/// Desde este minuto se pide partir la prueba.
const SPLIT_MIN: u64 = 30;
/// Código con el que Windows termina un programa al que se le dio Ctrl+C.
const CONTROL_C_EXIT: i32 = 0xC000_013A_u32 as i32;

type Reply = Result<Value, Failure>;

/// A la salida de error, para no mezclarse con la del comando.
fn say(text: impl Display) {
    // Sin `eprintln!`, que entra en pánico si la herramienta cerró la tubería.
    let _ = writeln!(std::io::stderr(), "coord: {text}");
}

/// Un tiempo que las pruebas pueden acortar.
fn shortened(name: &str, ms: u64) -> Duration {
    let test = cfg!(debug_assertions)
        .then(|| std::env::var(name).ok()?.parse().ok())
        .flatten();
    Duration::from_millis(test.unwrap_or(ms))
}

/// Cada cuánto se mide y se late.
fn interval() -> Duration {
    shortened("COORD_BEAT_MS", 5000)
}

/// El aviso número `notice` de una prueba en marcha. Sin dato del tablero no se dice cuántas esperan.
fn progress(notice: u64, waiting: Option<u64>) -> String {
    let minutes = notice * NOTICE_MIN;
    let mut text = format!("la prueba lleva {minutes} min");
    match waiting {
        Some(0) => text += "; no espera ninguna otra",
        Some(1) => text += "; espera 1 más",
        Some(n) => text += &format!("; esperan {n} más"),
        None => {}
    }
    if minutes >= SPLIT_MIN {
        text += ". Pártala: termine esta parte, suelte el turno y siga con el resto en otra";
    }
    text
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
                if answer.send(http::post_within(&path, &body, timeout)).is_err() {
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

fn end(lease: Option<&str>, outcome: &str, exit_code: Option<i32>, peak_mb: u64) {
    let Some(id) = lease else { return };
    let mut body = json!({ "outcome": outcome });
    if let Some(code) = exit_code {
        body["exit_code"] = code.into();
    }
    if peak_mb > 0 {
        body["peak_mb"] = peak_mb.into();
    }
    let timeout = Duration::from_secs(if outcome == "finished" { 10 } else { 2 });
    // Sin respuesta, la reserva vence sola.
    let _ = http::post_within(&format!("/api/v1/leases/{id}/end"), &body, timeout);
}

struct Reserved {
    id: String,
    reply: Value,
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
            Ok(Some(Reserved { id, reply }))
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
    let interrupted = Arc::new(AtomicBool::new(false));
    let flag = interrupted.clone();
    if ctrlc::set_handler(move || flag.store(true, Ordering::SeqCst)).is_err() {
        say("no se pudo atender Ctrl+C");
    }
    let lock = config::ensure_dir().and_then(|dir| Ok(Lock::open(&dir)?));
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
    interrupted: &AtomicBool,
    tie: &Tie,
    lock: &mut Lock,
) -> Result<i32, i32> {
    let start = Instant::now();
    let every = interval();
    let mut sampler = Sampler::new();
    let mut host = sampler.host();
    let heavy = args.ram_mb >= HEAVY_MB || u64::from(args.cpu) * 2 >= u64::from(host.cpu_threads);
    let mut beats = Beats::new();

    let mut lease = None;
    let mut granted = false;
    // Lo último que se le dijo a la persona, para escribirlo solo cuando cambia.
    let mut told = String::new();
    let mut tell = |text: String| {
        if told != text {
            say(&text);
            told = text;
        }
    };
    let queued = |reply: &Value| {
        let reason = reply["reason"].as_str().unwrap_or("esperando cupo");
        match reply["position"].as_u64() {
            Some(position) => format!("en cola, lugar {position}: {reason}"),
            None => format!("en cola: {reason}"),
        }
    };
    match reserve(args, &host)? {
        Some(Reserved { id, reply }) => {
            granted = reply["status"] == "running";
            if !granted {
                tell(queued(&reply));
            }
            lease = Some(id);
        }
        None => go_local(args, &host)?,
    }

    // Espera: cupo en el tablero y candado de la PC.
    let mut failed = 0;
    let mut next = Instant::now() + every;
    loop {
        if interrupted.load(Ordering::SeqCst) {
            end(lease.as_deref(), "cancelled", None, 0);
            return Ok(130);
        }
        if lease.is_none() {
            if !lock.try_exclusive() {
                tell("esperando a que termine otra prueba en esta PC".into());
            } else {
                let need = args.ram_mb.saturating_add(MARGIN_MB);
                if host.ram_free_mb >= need {
                    break;
                }
                // Sin cifras exactas: cambiarían a cada lectura.
                tell(format!("esperando RAM libre: hacen falta {need} MB"));
            }
        } else if granted {
            if lock.try_shared(heavy) {
                break;
            }
            tell("esperando a que termine otra prueba en esta PC".into());
        }

        // Después de intentarlo: aunque el tablero haya tardado, con cupo se corre.
        if start.elapsed() >= args.wait {
            say("se venció la espera y el comando no corrió. Vuelva a intentarlo o dé más tiempo con --wait.");
            end(lease.as_deref(), "cancelled", None, 0);
            return Ok(75);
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
        if let Some(reply) = beats.reply()
            && lease.is_some()
        {
            let local = match reply {
                Ok(reply) => {
                    failed = 0;
                    if reply["status"] == "cancelled" {
                        say("la persona liberó la reserva; el comando no corrió");
                        return Ok(75);
                    }
                    granted = reply["status"] == "running";
                    if !granted {
                        tell(queued(&reply));
                    }
                    false
                }
                Err(Failure::Rejected { status: status @ (401 | 404 | 409), message }) => {
                    explain_rejection(status, &message);
                    true
                }
                Err(_) => {
                    failed += 1;
                    // Con el cupo ya dado, solo falta el candado: se sigue latiendo.
                    !granted && failed >= 3
                }
            };
            if local {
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
    // Lectura en la que se vio que, casi sin RAM, el tablero no decide.
    let mut alone = None;
    let (mut used, mut peak, mut low) = (0, 0, 0);
    let mut next = Instant::now() + every;
    let started = Instant::now();
    let notice_every = shortened("COORD_NOTICE_MS", NOTICE_MIN * 60_000).max(TICK);
    let mut notices = 0;
    let mut waiting = None;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                // El hijo recibe el Ctrl+C a la vez que `coord`, a veces antes.
                thread::sleep(TICK);
                let code = exit_code(status);
                if interrupted.load(Ordering::SeqCst) || code == CONTROL_C_EXIT {
                    end(lease.as_deref(), "cancelled", None, peak);
                    return Ok(130);
                }
                end(lease.as_deref(), "finished", Some(code), peak);
                return Ok(code);
            }
            Ok(None) => {}
            Err(e) => {
                say(format!("no se pudo seguir al comando: {e}"));
                tree.kill(&mut child);
                end(lease.as_deref(), "cancelled", None, peak);
                return Ok(1);
            }
        }
        if interrupted.load(Ordering::SeqCst) {
            tree.kill(&mut child);
            end(lease.as_deref(), "cancelled", None, peak);
            return Ok(130);
        }
        if Instant::now() >= next {
            host = sampler.host();
            used = tie.used_mb(&mut sampler.0, Some(&tree));
            peak = peak.max(used);
            low = if host.ram_free_mb < LOW_MB { low + 1 } else { 0 };
            if low == 0 {
                alone = None;
            }
            match &lease {
                Some(id) => beats.beat(id, used, &host),
                None if low >= 2 => _ = alone.get_or_insert(low),
                None => {}
            }
            next = Instant::now() + every;
        }
        if let Some(reply) = beats.reply()
            && lease.is_some()
        {
            // Un dato viejo no se repite.
            waiting = reply.as_ref().ok().and_then(|r| r["waiting"].as_u64());
            match reply {
                Ok(reply) if reply["kill"] == true => break,
                Ok(reply) if reply["status"] == "cancelled" => {
                    say("la persona liberó la reserva; la prueba sigue sin ella");
                    lease = None;
                    waiting = None;
                }
                Ok(_) => alone = None,
                Err(Failure::Rejected { status: status @ (401 | 404 | 409), message }) => {
                    explain_rejection(status, &message);
                    lease = None;
                }
                Err(_) if low >= 2 => _ = alone.get_or_insert(low),
                Err(_) => {}
            }
        }
        // Si el tablero no decide, decide `coord`: ya si se pasó de lo reservado, y si no,
        // dos lecturas después (10 segundos).
        if alone.is_some_and(|at| used > args.ram_mb || low >= at + 2) {
            break;
        }
        // Se cuenta por tiempo cumplido: si la PC se suspendió, sale un solo aviso.
        let due = (started.elapsed().as_millis() / notice_every.as_millis()) as u64;
        if due > notices {
            notices = due;
            say(progress(notices, waiting));
        }
        thread::sleep(TICK);
    }

    tree.kill(&mut child);
    say(format!(
        "se cortó la prueba porque la PC quedó casi sin RAM libre: reservó {} MB y usaba {used} MB. Pida más RAM o cierre otros programas y vuelva a correrla.",
        args.ram_mb
    ));
    end(lease.as_deref(), "killed", None, peak);
    Ok(137)
}

fn exit_code(status: ExitStatus) -> i32 {
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return 128 + signal;
    }
    status.code().unwrap_or(1)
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
        .flat_map(|dir| candidates(dir.join(name)))
        .find(|path| runnable(path))
        .and_then(|path| std::path::absolute(path).ok())
}

/// `pnpm` es `pnpm.cmd`; el `pnpm` sin extensión que hay al lado es para `sh` y no sirve.
#[cfg(windows)]
fn candidates(base: PathBuf) -> Vec<PathBuf> {
    let list = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
    let extensions: Vec<&str> = list.split(';').filter(|e| !e.is_empty()).collect();
    let as_is = base.extension().is_some_and(|own| {
        extensions.iter().any(|e| own.eq_ignore_ascii_case(e.trim_start_matches('.')))
    });
    let with = |extension: &str| {
        let mut path = OsString::from(&base);
        path.push(extension);
        PathBuf::from(path)
    };
    let mut all: Vec<PathBuf> = extensions.iter().map(|e| with(e)).collect();
    if as_is {
        all.insert(0, base.clone());
    }
    all
}

#[cfg(unix)]
fn candidates(base: PathBuf) -> Vec<PathBuf> {
    vec![base]
}

fn runnable(path: &Path) -> bool {
    let Ok(metadata) = path.metadata() else { return false };
    #[cfg(unix)]
    if std::os::unix::fs::PermissionsExt::mode(&metadata.permissions()) & 0o111 == 0 {
        return false;
    }
    metadata.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_text() {
        assert_eq!(progress(1, None), "la prueba lleva 5 min");
        assert_eq!(progress(1, Some(0)), "la prueba lleva 5 min; no espera ninguna otra");
        assert_eq!(progress(5, Some(1)), "la prueba lleva 25 min; espera 1 más");
        let split = "Pártala: termine esta parte, suelte el turno y siga con el resto en otra";
        assert_eq!(progress(6, Some(2)), format!("la prueba lleva 30 min; esperan 2 más. {split}"));
        assert_eq!(progress(7, None), format!("la prueba lleva 35 min. {split}"));
    }
}
