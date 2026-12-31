//! Linux: el núcleo avisa cuando muere un proceso y entrega los huérfanos a `coord`.

use std::io;
use std::process::{Command, Stdio};
use std::time::Duration;

use libc::{c_int, pid_t};
use sysinfo::System;

use super::unix::{FROM_TERMINAL, Notice, OUTER_DIED};
use crate::machine;

/// La mandó el núcleo, no un programa.
const SI_KERNEL: c_int = 0x80;
/// Cuánto espera el `coord` de afuera entre vueltas. Si termina el trabajador, despierta antes.
pub const NAP: Duration = Duration::from_millis(500);

/// Para el hijo, antes de `exec`: recibir `signal` cuando muera `parent`.
pub fn die_with(parent: pid_t, signal: c_int) -> io::Result<()> {
    // SAFETY: solo llamadas al sistema, permitidas entre `fork` y `exec`.
    unsafe {
        if libc::prctl(libc::PR_SET_PDEATHSIG, signal, 0, 0, 0) != 0 {
            return Err(io::Error::last_os_error());
        }
        // Pudo morir antes de la llamada.
        if libc::getppid() != parent {
            libc::_exit(1);
        }
    }
    Ok(())
}

pub fn prepare(worker: bool) {
    // SAFETY: solo cambian atributos de este proceso; el texto termina en cero.
    unsafe {
        // Los huérfanos de lo que lance este proceso pasan a colgar de él y no de `systemd`.
        libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0);
        if worker {
            // Con otro nombre, `pkill coord` no mata a los dos a la vez.
            libc::prctl(libc::PR_SET_NAME, c"vigia-prueba".as_ptr(), 0, 0, 0);
        }
    }
}

/// Sirve aunque el instalador haya reemplazado el archivo.
pub fn own_program() -> Option<std::path::PathBuf> {
    Some("/proc/self/exe".into())
}

/// Lo avisa el núcleo con `OUTER_DIED`.
pub fn outer_is_gone(_: Option<pid_t>) -> bool {
    false
}

/// También vuelve si terminó un hijo. El sistema dice quién mandó cada señal.
pub fn next_signal(waited: &libc::sigset_t, timeout: Duration) -> Option<Notice> {
    // SAFETY: los tres valores son de este bloque.
    let (signal, code) = unsafe {
        let mut info: libc::siginfo_t = std::mem::zeroed();
        let mut wait: libc::timespec = std::mem::zeroed();
        wait.tv_sec = timeout.as_secs() as _;
        wait.tv_nsec = timeout.subsec_nanos() as _;
        (libc::sigtimedwait(waited, &mut info, &wait), info.si_code)
    };
    match signal {
        OUTER_DIED => Some(Notice::OuterDied),
        FROM_TERMINAL => Some(Notice::Terminal),
        libc::SIGINT | libc::SIGTERM | libc::SIGHUP if code == SI_KERNEL => Some(Notice::Terminal),
        libc::SIGINT | libc::SIGTERM | libc::SIGHUP => Some(Notice::Program(signal)),
        _ => None,
    }
}

/// Lo que cuelga de este proceso. Los huérfanos también, por `PR_SET_CHILD_SUBREAPER`.
pub struct Family;

impl Family {
    pub fn new() -> Self {
        Family
    }

    /// Recoge a los huérfanos que terminaron, sin tocar a `except`, cuyo código lee `Child`.
    /// Sin esto, quien espera que uno termine lo vería seguir.
    pub fn tick(&mut self, except: Option<u32>) {
        loop {
            // SAFETY: `info` es de este bloque; con `WNOWAIT` solo se mira.
            let pid = unsafe {
                let mut info: libc::siginfo_t = std::mem::zeroed();
                let options = libc::WEXITED | libc::WNOHANG | libc::WNOWAIT;
                if libc::waitid(libc::P_ALL, 0, &mut info, options) != 0 {
                    return;
                }
                info.si_pid()
            };
            if pid == 0 || Some(pid as u32) == except {
                return;
            }
            // SAFETY: ya terminó y no es de ningún `Child`.
            unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) };
        }
    }

    /// Los que siguen vivos.
    pub fn living(&mut self, system: &mut System) -> Vec<u32> {
        let own = std::process::id();
        machine::living(system, |system, pid| pid != own && machine::descends(system, pid, own))
    }

    pub fn knows(&self, _: &System, _: u32) -> bool {
        false
    }
}

/// La memoria de un proceso, con cada página compartida repartida entre quienes la usan.
pub fn proportional(pid: u32) -> Option<u64> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok()?;
    let line = text.lines().find_map(|l| l.strip_prefix("Pss:"))?;
    line.trim().strip_suffix("kB")?.trim().parse::<u64>().ok().map(|kb| kb * 1024)
}

/// Cuánto tiempo lleva trabajando el disco de `path`, en milisegundos. No todos los sistemas de
/// archivos dicen en qué disco están.
pub fn disk_busy_ms(path: &std::path::Path) -> Option<u64> {
    let device = std::os::unix::fs::MetadataExt::dev(&path.metadata().ok()?);
    let wanted = (libc::major(device).to_string(), libc::minor(device).to_string());
    let text = std::fs::read_to_string("/proc/diskstats").ok()?;
    text.lines().find_map(|line| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        (fields.first() == Some(&wanted.0.as_str()) && fields.get(1) == Some(&wanted.1.as_str()))
            .then(|| fields.get(12)?.parse().ok())?
    })
}

pub fn read_temp() -> Option<f32> {
    let components = sysinfo::Components::new_with_refreshed_list().ok()?;
    machine::cpu_temp(components.iter().filter_map(|c| Some((c.label(), c.temperature()?))))
}

/// Cuándo empezó un proceso, contado desde el arranque de la PC: la hora del reloj puede corregirse.
pub fn process_start_time(pid: u32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // El nombre va entre paréntesis y puede traer espacios. Después, el inicio es el campo 20.
    stat.rsplit_once(')')?.1.split_whitespace().nth(19)?.parse().ok()
}

pub fn open_browser(url: &str) {
    // Sin escritorio, `xdg-open` abriría un navegador de texto.
    if ["DISPLAY", "WAYLAND_DISPLAY"].iter().all(|v| std::env::var_os(v).is_none_or(|v| v.is_empty())) {
        return;
    }
    let mut command = Command::new("xdg-open");
    // En su propia sesión: al cerrar la terminal o la herramienta, el navegador sigue.
    // SAFETY: `setsid` se puede llamar entre `fork` y `exec`.
    unsafe {
        std::os::unix::process::CommandExt::pre_exec(&mut command, || {
            libc::setsid();
            Ok(())
        })
    };
    // Si no se puede abrir, la persona usa el enlace.
    let _ = command.arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}
