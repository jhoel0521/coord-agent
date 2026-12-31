//! Windows: dos Job Objects con «matar al cerrar», uno de `coord`, que se hereda a todo lo que
//! lanza, y otro anidado por prueba, para cortarla sin morir con ella.

use std::collections::HashSet;
use std::ffi::OsString;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sysinfo::System;
use win32job::{ExtendedLimitInfo, Job};

use crate::machine;

/// Código con el que Windows termina un programa al que se le dio Ctrl+C.
const CONTROL_C_EXIT: i32 = 0xC000_013A_u32 as i32;

/// No hace falta: el Job Object cierra la prueba aunque maten a `coord`.
pub fn guard() -> Option<i32> {
    None
}

pub fn is_worker() -> bool {
    false
}

pub struct Interrupt(Arc<AtomicBool>);

impl Interrupt {
    /// El segundo valor dice si se pudo atender Ctrl+C.
    pub fn new() -> (Self, bool) {
        let interrupted = Arc::new(AtomicBool::new(false));
        let flag = interrupted.clone();
        let attended = ctrlc::set_handler(move || flag.store(true, Ordering::SeqCst)).is_ok();
        (Interrupt(interrupted), attended)
    }

    pub fn requested(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

fn kill_on_close() -> Option<Job> {
    let mut info = ExtendedLimitInfo::new();
    info.limit_kill_on_job_close();
    Job::create_with_limit_info(&info).ok()
}

pub struct Tie(Option<&'static Job>);

pub struct Tree(Option<Job>);

impl Tie {
    /// Hay que llamarla antes de lanzar la prueba.
    pub fn new() -> Self {
        let job = kill_on_close().filter(|job| job.assign_current_process().is_ok());
        // Nunca se suelta: cerrar el Job mata a `coord` antes de devolver su código.
        Tie(job.map(|job| &*Box::leak(Box::new(job))))
    }

    pub fn spawn(&self, command: &mut Command) -> io::Result<(Child, Tree)> {
        let child = command.spawn()?;
        // Si falla porque ya terminó, no hay nada que atar.
        let job = kill_on_close()
            .filter(|job| job.assign_process(child.as_raw_handle() as isize).is_ok());
        Ok((child, Tree(job)))
    }

    /// RAM de `coord` y de todo lo que lanzó, incluidos los nietos huérfanos.
    pub fn used_mb(&self, system: &mut System, tree: Option<&Tree>) -> u64 {
        let job = self.0.or_else(|| tree.and_then(|t| t.0.as_ref()));
        let own = std::process::id();
        match job.and_then(|job| job.query_process_id_list().ok()) {
            Some(ids) => {
                let ids: HashSet<u32> = ids.into_iter().map(|id| id as u32).collect();
                machine::used_mb(system, |_, pid| pid == own || ids.contains(&pid))
            }
            None => machine::used_mb(system, |system, pid| machine::descends(system, pid, own)),
        }
    }
}

impl Tree {
    pub fn tick(&mut self) {}

    /// La consola ya avisó a la prueba; no se espera a que limpie.
    pub fn stop(&mut self, _: &mut Child, _: &Interrupt) {}

    /// Termina la prueba y sus descendientes.
    pub fn kill(&mut self, child: &mut Child) {
        // Al cerrarse el Job mueren todos.
        self.0 = None;
        let _ = child.kill();
        let _ = child.wait();
    }

    /// Lo que la prueba dejó se cierra solo, al soltar el Job.
    pub fn close(&mut self, _: &mut Child) {}
}

pub fn exit_code(status: ExitStatus) -> i32 {
    status.code().unwrap_or(1)
}

/// ¿Con este código termina un programa al que solo le llegó Ctrl+C?
pub fn means_interrupted(code: i32) -> bool {
    code == CONTROL_C_EXIT
}

/// `pnpm` es `pnpm.cmd`; el `pnpm` sin extensión que hay al lado es para `sh` y no sirve.
pub fn candidates(base: PathBuf) -> Vec<PathBuf> {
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

pub fn runnable(path: &Path) -> bool {
    path.is_file()
}

/// La carpeta personal ya es solo de la persona.
pub fn private_file(_: &mut std::fs::OpenOptions) {}

pub fn private_dir(_: &Path) -> io::Result<()> {
    Ok(())
}

/// Todavía no se mide en este sistema.
pub fn disk_busy_ms(_: &Path) -> Option<u64> {
    None
}

/// Espacio que puede usar la persona en el disco de `path`.
pub fn disk_free_mb(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(dir: *const u16, free: *mut u64, total: *mut u64, all: *mut u64) -> i32;
    }
    let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    let null = std::ptr::null_mut();
    // SAFETY: el texto termina en cero y `free` está vivo; los otros dos pueden ser nulos.
    (unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, null, null) } != 0).then_some(free / 1_048_576)
}

/// Se usa la residente completa.
pub fn proportional(_: u32) -> Option<u64> {
    None
}

/// Solo sirve LibreHardwareMonitor, si está abierto.
pub fn read_temp() -> Option<f32> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_millis(300)))
        // `localhost` por IPv6 agotaría el tiempo antes de probar IPv4.
        .ip_family(ureq::config::IpFamily::Ipv4Only)
        .proxy(None)
        .build()
        .into();
    let text = agent.get("http://localhost:8085/data.json").call().ok()?.body_mut().read_to_string();
    machine::libre_hardware_temp(&serde_json::from_str(&text.ok()?).ok()?)
}

pub fn process_start_time(pid: u32) -> Option<u64> {
    machine::start_time(pid)
}

pub fn open_browser(url: &str) {
    // Si no se puede abrir, la persona usa el enlace.
    let _ = Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}
