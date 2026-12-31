//! Lo común de Linux y Mac.
//!
//! `coord run` son dos procesos: el de afuera, que ve la terminal, y un trabajador que lanza la
//! prueba. Si muere uno, el otro cierra la prueba. Cómo se entera cada uno y cómo se sigue a los
//! procesos separados es de cada sistema.

use std::cell::{Cell, RefCell};
use std::io;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::time::{Duration, Instant};

use libc::{c_int, pid_t};
use sysinfo::System;

use super::system;
use crate::core::stop::{CLOSING, From, GRACE, Notices};
use crate::machine;

const PAUSE: Duration = Duration::from_millis(20);
/// Le dice al trabajador quién es el `coord` de afuera.
const WORKER: &str = "COORD_WORKER";
/// Del `coord` de afuera al trabajador: la terminal ya avisó a la prueba.
pub(super) const FROM_TERMINAL: c_int = libc::SIGUSR1;
/// Al trabajador: murió el `coord` de afuera.
pub(super) const OUTER_DIED: c_int = libc::SIGUSR2;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Notice {
    /// La prueba ya lo recibió, porque está en primer plano.
    Terminal,
    /// Se lo mandaron solo a `coord`, con esta señal.
    Program(c_int),
    OuterDied,
}

impl Notice {
    fn to_worker(self) -> c_int {
        match self {
            Notice::Terminal => FROM_TERMINAL,
            Notice::Program(signal) => signal,
            Notice::OuterDied => OUTER_DIED,
        }
    }

    fn from(self) -> From {
        match self {
            Notice::Terminal => From::Terminal,
            Notice::Program(_) => From::Program,
            Notice::OuterDied => From::OuterDied,
        }
    }
}

/// Todas las que se bloquean. `SIGTTOU`, para que el trabajador pueda escribir en la terminal;
/// `SIGCHLD`, para que el de afuera despierte apenas termina el trabajador.
fn blocked() -> libc::sigset_t {
    set(&[
        libc::SIGINT,
        libc::SIGTERM,
        libc::SIGHUP,
        FROM_TERMINAL,
        OUTER_DIED,
        libc::SIGCHLD,
        libc::SIGTTOU,
    ])
}

pub(super) fn set(signals: &[c_int]) -> libc::sigset_t {
    // SAFETY: `sigemptyset` inicia el conjunto antes de usarlo.
    unsafe {
        let mut set = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        for signal in signals {
            libc::sigaddset(&mut set, *signal);
        }
        set
    }
}

/// Para la prueba, antes de `exec`: recibe las señales como si no hubiera `coord`.
fn restore() {
    // SAFETY: permitido entre `fork` y `exec`.
    unsafe { libc::sigprocmask(libc::SIG_UNBLOCK, &blocked(), std::ptr::null_mut()) };
}

/// Las señales quedan bloqueadas y se leen cuando toca.
pub struct Interrupt {
    waited: libc::sigset_t,
    /// El `coord` de afuera, si este es el trabajador.
    outer: Option<pid_t>,
    start: Instant,
    first: Cell<Option<Notice>>,
    notices: RefCell<Notices>,
}

impl Interrupt {
    /// Hay que crearla antes que cualquier hilo, para que todos hereden el bloqueo.
    /// El segundo valor dice si se pudo atender Ctrl+C.
    pub fn new() -> (Self, bool) {
        let mut waited =
            vec![libc::SIGINT, libc::SIGTERM, FROM_TERMINAL, OUTER_DIED, libc::SIGCHLD];
        // SAFETY: solo consulta y bloqueo de señales de este proceso.
        unsafe {
            let mut now: libc::sigaction = std::mem::zeroed();
            libc::sigaction(libc::SIGHUP, std::ptr::null(), &mut now);
            // Con `nohup`, cerrar la terminal no interrumpe.
            if now.sa_sigaction != libc::SIG_IGN {
                waited.push(libc::SIGHUP);
            }
            libc::pthread_sigmask(libc::SIG_BLOCK, &blocked(), std::ptr::null_mut());
        }
        let interrupt = Interrupt {
            waited: set(&waited),
            outer: outer(),
            start: Instant::now(),
            first: Cell::new(None),
            notices: RefCell::new(Notices::new()),
        };
        (interrupt, true)
    }

    /// El siguiente aviso, esperando `timeout` como máximo. También puede volver antes sin nada.
    fn next(&self, timeout: Duration) -> Option<Notice> {
        system::next_signal(&self.waited, timeout)
    }

    fn poll(&self) {
        // Sin espera, `next` también da `None` por un hijo: se mira hasta tres veces.
        for _ in 0..3 {
            if let Some(notice) = self.next(Duration::ZERO) {
                self.note(notice);
            }
        }
        if self.first.get().is_none() && system::outer_is_gone(self.outer) {
            self.note(Notice::OuterDied);
        }
    }

    fn note(&self, notice: Notice) {
        if self.notices.borrow_mut().note(notice.from(), self.start.elapsed()) {
            self.first.set(Some(notice));
        }
    }

    pub fn requested(&self) -> bool {
        self.notice().is_some()
    }

    /// El primer aviso.
    fn notice(&self) -> Option<Notice> {
        self.poll();
        self.first.get()
    }

    /// Hubo un segundo aviso: no se espera más.
    fn insisted(&self) -> bool {
        self.poll();
        self.notices.borrow().insisted()
    }
}

pub(super) fn own() -> pid_t {
    std::process::id() as pid_t
}

fn outer() -> Option<pid_t> {
    let outer = std::env::var(WORKER).ok()?.parse().ok()?;
    // SAFETY: solo consulta. Si no coincide, la variable viene de otro `coord`.
    (unsafe { libc::getppid() } == outer).then_some(outer)
}

pub fn is_worker() -> bool {
    outer().is_some()
}

/// Divide a `coord run` en dos procesos que se cuidan entre sí. En el de afuera devuelve el
/// código con el que terminar; en el trabajador, `None`, y sigue con la reserva y la prueba.
pub fn guard() -> Option<i32> {
    system::prepare(outer().is_some());
    if outer().is_some() {
        return None;
    }
    let (interrupt, _) = Interrupt::new();
    let own = own();
    let mut args = std::env::args_os();
    let mut command = Command::new(system::own_program()?);
    command.arg0(args.next().unwrap_or_else(|| "coord".into())).args(args);
    // En su propio grupo, para sobrevivir si matan al de la terminal.
    command.env(WORKER, own.to_string()).process_group(0);
    // SAFETY: `die_with` se puede llamar entre `fork` y `exec`.
    unsafe { command.pre_exec(move || system::die_with(own, OUTER_DIED)) };
    // Sin trabajador, la prueba corre igual desde este proceso.
    let mut worker = command.spawn().ok()?;
    let mut family = system::Family::new();
    loop {
        match worker.try_wait() {
            Ok(None) => {}
            Ok(Some(status)) => {
                if let Some(code) = status.code() {
                    return Some(code);
                }
                close_all(&mut family);
                let text = "coord: el programa se cerró de golpe y se cerró la prueba\n";
                let _ = io::Write::write_all(&mut io::stderr(), text.as_bytes());
                return Some(1);
            }
            Err(_) => {
                let _ = worker.kill();
                let _ = worker.wait();
                close_all(&mut family);
                return Some(1);
            }
        }
        family.tick(Some(worker.id()));
        if let Some(notice) = interrupt.next(system::NAP) {
            // SAFETY: el trabajador sigue sin recoger, así que su número es suyo.
            unsafe { libc::kill(worker.id() as pid_t, notice.to_worker()) };
        }
    }
}

fn send(pids: &[u32], signal: c_int) {
    for pid in pids {
        // SAFETY: solo señales a procesos que lanzó `coord`.
        unsafe { libc::kill(*pid as pid_t, signal) };
    }
}

fn new_system() -> System {
    System::new().expect("No se puede medir esta PC")
}

/// Mata todo lo que lanzó este proceso, en vueltas: alguno puede nacer mientras tanto.
fn close_all(family: &mut system::Family) {
    let mut system = new_system();
    let deadline = Instant::now() + CLOSING;
    loop {
        family.tick(None);
        let left = family.living(&mut system);
        if left.is_empty() || Instant::now() >= deadline {
            return;
        }
        send(&left, libc::SIGKILL);
        std::thread::sleep(PAUSE);
    }
}

pub struct Tie;

/// La prueba: todo lo que lanzó este proceso.
pub struct Tree {
    root: u32,
    /// El grupo que la terminal tiene en primer plano.
    group: pid_t,
    family: system::Family,
}

impl Tie {
    pub fn new() -> Self {
        Tie
    }

    pub fn spawn(&self, command: &mut Command) -> io::Result<(Child, Tree)> {
        // En el grupo del `coord` de afuera: lee del teclado y recibe Ctrl+C.
        // SAFETY: solo consulta; 0 es este proceso.
        let group = unsafe { libc::getpgid(outer().unwrap_or(0)) };
        let own = own();
        command.env_remove(WORKER).process_group(group);
        // SAFETY: las dos se pueden llamar entre `fork` y `exec`.
        unsafe {
            command.pre_exec(move || {
                restore();
                system::die_with(own, libc::SIGKILL)
            })
        };
        let child = command.spawn()?;
        let root = child.id();
        Ok((child, Tree { root, group, family: system::Family::new() }))
    }

    /// RAM de `coord` y de todo lo que lanzó, incluidos los huérfanos.
    pub fn used_mb(&self, system: &mut System, tree: Option<&Tree>) -> u64 {
        let own = std::process::id();
        machine::used_mb(system, |system, pid| {
            machine::descends(system, pid, own) || tree.is_some_and(|t| t.family.knows(system, pid))
        })
    }
}

impl Tree {
    /// Hay que llamarla en cada vuelta: recoge a los huérfanos que terminaron o los anota.
    pub fn tick(&mut self) {
        self.family.tick(Some(self.root));
    }

    /// Avisa a la prueba y le da tiempo para limpiar. Después hay que llamar a `kill`.
    pub fn stop(&mut self, child: &mut Child, interrupt: &Interrupt) {
        let mut system = new_system();
        let all = self.family.living(&mut system);
        match interrupt.notice() {
            // Nadie espera la limpieza y la PC puede estar sin memoria.
            None | Some(Notice::OuterDied) => return,
            Some(Notice::Terminal) => {
                // SAFETY: solo consulta. La terminal ya avisó a los de su grupo.
                let away = |pid: &u32| unsafe { libc::getpgid(*pid as pid_t) } != self.group;
                send(&all.into_iter().filter(away).collect::<Vec<_>>(), libc::SIGTERM);
            }
            Some(Notice::Program(signal)) => send(&all, signal),
        }
        let deadline = Instant::now() + GRACE;
        while Instant::now() < deadline && !interrupt.insisted() {
            let ended = !matches!(child.try_wait(), Ok(None));
            self.family.tick((!ended).then_some(self.root));
            if ended && self.family.living(&mut system).is_empty() {
                return;
            }
            std::thread::sleep(PAUSE);
        }
    }

    /// Termina la prueba y sus descendientes.
    pub fn kill(&mut self, child: &mut Child) {
        let _ = child.kill();
        let _ = child.wait();
        close_all(&mut self.family);
    }

    /// Cierra lo que la prueba dejó al terminar.
    pub fn close(&mut self, child: &mut Child) {
        self.kill(child);
    }
}

/// Espacio que puede usar la persona en el disco de `path`.
pub fn disk_free_mb(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: `statvfs` solo escribe en `info`, que es de este bloque.
    unsafe {
        let mut info: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(path.as_ptr(), &mut info) == 0)
            .then(|| (info.f_bavail as u64).saturating_mul(info.f_frsize as u64) / 1_048_576)
    }
}

pub fn exit_code(status: ExitStatus) -> i32 {
    status.signal().map(|signal| 128 + signal).or(status.code()).unwrap_or(1)
}

/// ¿Con este código termina un programa al que solo le llegó Ctrl+C?
pub fn means_interrupted(_: i32) -> bool {
    false
}

/// Los archivos con los que se puede llamar a un comando.
pub fn candidates(base: PathBuf) -> Vec<PathBuf> {
    vec![base]
}

pub fn runnable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Solo la persona puede leer el archivo que se cree.
pub fn private_file(options: &mut std::fs::OpenOptions) {
    std::os::unix::fs::OpenOptionsExt::mode(options, 0o600);
}

pub fn private_dir(dir: &Path) -> io::Result<()> {
    std::fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))
}
