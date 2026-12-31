//! Mac: el sistema no avisa cuando muere un proceso ni entrega los huérfanos, así que `coord`
//! mira cada medio segundo y recuerda los procesos que vio.
//!
//! Límites: un proceso que nace y se separa entre dos miradas puede escaparse, y si mueren a la vez
//! los dos `coord`, nadie cierra la prueba.

use std::collections::HashMap;
use std::io;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use libc::{c_int, pid_t};
use sysinfo::System;

use super::unix::{FROM_TERMINAL, Notice, OUTER_DIED, set};
use crate::machine;

/// Cada cuánto se busca a los descendientes: mirar todos los procesos cuesta.
const LOOK: Duration = Duration::from_millis(500);
/// Cuánto espera el `coord` de afuera antes de mirar si terminó el trabajador: nada lo despierta.
pub const NAP: Duration = Duration::from_millis(50);
const PAUSE: Duration = Duration::from_millis(20);

pub fn die_with(_: pid_t, _: c_int) -> io::Result<()> {
    Ok(())
}

pub fn prepare(_: bool) {}

pub fn own_program() -> Option<std::path::PathBuf> {
    std::env::current_exe().ok()
}

pub fn outer_is_gone(outer: Option<pid_t>) -> bool {
    // SAFETY: solo consulta.
    outer.is_some_and(|outer| unsafe { libc::getppid() } != outer)
}

/// Mac no tiene `sigtimedwait` ni dice quién mandó la señal: Ctrl+C y el cierre de la terminal se
/// toman como de la terminal, que ya avisó a la prueba.
pub fn next_signal(waited: &libc::sigset_t, timeout: Duration) -> Option<Notice> {
    let deadline = Instant::now() + timeout;
    loop {
        for signal in
            [OUTER_DIED, FROM_TERMINAL, libc::SIGINT, libc::SIGHUP, libc::SIGTERM, libc::SIGCHLD]
        {
            // SAFETY: los valores son de este bloque; `sigwait` no espera, porque ya está pendiente.
            let taken = unsafe {
                let mut pending: libc::sigset_t = std::mem::zeroed();
                libc::sigpending(&mut pending);
                let mut got = 0;
                libc::sigismember(waited, signal) == 1
                    && libc::sigismember(&pending, signal) == 1
                    && libc::sigwait(&set(&[signal]), &mut got) == 0
            };
            if taken {
                return match signal {
                    OUTER_DIED => Some(Notice::OuterDied),
                    libc::SIGTERM => Some(Notice::Program(signal)),
                    libc::SIGCHLD => None,
                    _ => Some(Notice::Terminal),
                };
            }
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(PAUSE);
    }
}

/// Los descendientes vistos, con su inicio, para no confundir un número reutilizado.
pub struct Family {
    seen: HashMap<u32, u64>,
    /// Se presta en cada mirada.
    system: Option<System>,
    looked: Option<Instant>,
}

impl Family {
    pub fn new() -> Self {
        Family { seen: HashMap::new(), system: System::new().ok(), looked: None }
    }

    pub fn tick(&mut self, _: Option<u32>) {
        if self.looked.is_some_and(|at| at.elapsed() < LOOK) {
            return;
        }
        if let Some(mut system) = self.system.take() {
            self.living(&mut system);
            self.system = Some(system);
        }
        self.looked = Some(Instant::now());
    }

    /// Los que siguen vivos. También los anota, con lo que hayan lanzado los ya vistos.
    pub fn living(&mut self, system: &mut System) -> Vec<u32> {
        let own = std::process::id();
        let left = machine::living(system, |system, pid| {
            pid != own && (machine::descends(system, pid, own) || self.from_known(system, pid))
        });
        self.seen = left.iter().filter_map(|pid| Some((*pid, start(system, *pid)?))).collect();
        left
    }

    pub fn knows(&self, system: &System, pid: u32) -> bool {
        self.seen.get(&pid).is_some_and(|started| start(system, pid) == Some(*started))
    }

    fn from_known(&self, system: &System, pid: u32) -> bool {
        self.seen.keys().any(|root| self.knows(system, *root) && machine::descends(system, pid, *root))
    }
}

fn start(system: &System, pid: u32) -> Option<u64> {
    Some(system.process(sysinfo::Pid::from_u32(pid))?.start_time())
}

/// Mac no la ofrece: se usa la residente, que puede contar más de una vez la compartida.
pub fn proportional(_: u32) -> Option<u64> {
    None
}

/// Todavía no se mide en este sistema.
pub fn disk_busy_ms(_: &std::path::Path) -> Option<u64> {
    None
}

pub fn read_temp() -> Option<f32> {
    None
}

pub fn process_start_time(pid: u32) -> Option<u64> {
    machine::start_time(pid)
}

pub fn open_browser(url: &str) {
    // Si no se puede abrir, la persona usa el enlace.
    let _ = Command::new("open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}
