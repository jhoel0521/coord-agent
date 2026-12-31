//! Lo que en Windows resuelven los Job Objects y la consola, y en Linux y Mac hace `coord`.

use std::fs::File;
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;

use super::*;

/// Cuenta los avisos que recibe. Con `limpia`, tarda medio segundo en limpiar y termina; si no, sigue.
pub const CLEANS: &str = "
import os, signal, sys, time
out, mode = sys.argv[1], sys.argv[2]
seen = []
for s in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP): signal.signal(s, lambda n, f: seen.append(n))
with open(out + '.pid', 'w') as f: f.write(str(os.getpid()))
while not (seen and mode == 'limpia'): time.sleep(0.02)
end = time.time() + 0.5
while time.time() < end: time.sleep(0.02)
with open(out, 'w') as f: f.write(' '.join(map(str, seen)))
";

pub fn signal(pid: i32, signal: i32) {
    // SAFETY: solo procesos que lanzó esta prueba; con signo menos, su grupo.
    assert_eq!(unsafe { libc::kill(pid, signal) }, 0);
}

pub fn all_dead_soon(pids: &[u32]) {
    let start = Instant::now();
    until("que mueran todos", || alive(pids) == 0);
    assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());
}

/// Si la prueba falla, que no queden procesos sueltos en la PC.
pub struct Cleanup(pub Vec<u32>);

impl Drop for Cleanup {
    fn drop(&mut self) {
        for pid in &self.0 {
            // SAFETY: los anotó un comando de esta prueba.
            unsafe { libc::kill(*pid as i32, libc::SIGKILL) };
        }
    }
}

/// Los tres procesos de `TREE`, con `coord` en su propio grupo.
pub fn tree(pc: &Pc) -> (Running, Vec<u32>, Cleanup) {
    let file = pc.path("pids");
    let mut command = pc.command(&["--ram", "3G", "--", "node", "-e", TREE, &file]);
    let running = Running::new(command.process_group(0).spawn().unwrap());
    until("los tres procesos", || read_pids(&file).len() == 3);
    let mut pids = read_pids(&file);
    let cleanup = Cleanup(pids.clone());
    pids.truncate(known());
    // En Mac se los busca cada medio segundo.
    #[cfg(target_os = "macos")]
    thread::sleep(Duration::from_millis(1000));
    (running, pids, cleanup)
}

#[test]
fn killing_the_group_kills_everything() {
    let (url, log) = grants();
    let pc = Pc::new("kill-group", &url);
    let (running, pids, _cleanup) = tree(&pc);
    signal(-(running.child.id() as i32), libc::SIGKILL);
    all_dead_soon(&pids);
    // La reserva se libera ya, sin esperar a que venza.
    until("el fin de la reserva", || bodies(&log, END).len() == 1);
    assert_eq!(bodies(&log, END)[0]["outcome"], "cancelled");
    let next = pc.run(&["--ram", "3G", "--wait", "5s", "--", "node", "-e", "console.log('libre')"]);
    assert_eq!((next.code, next.out.as_str()), (0, "libre\n"), "{}", next.err);
}

pub fn children(parent: u32) -> Vec<u32> {
    let mut system = sysinfo::System::new().expect("medir");
    system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    system
        .processes()
        .iter()
        .filter(|(_, p)| p.thread_kind().is_none() && p.parent().is_some_and(|p| p.as_u32() == parent))
        .map(|(pid, _)| pid.as_u32())
        .collect()
}

#[test]
fn killing_the_worker_kills_everything() {
    let (url, _) = grants();
    let pc = Pc::new("kill-worker", &url);
    let (running, pids, _cleanup) = tree(&pc);
    let worker = children(running.child.id());
    assert_eq!(worker.len(), 1);
    assert!(!pids.contains(&worker[0]), "la prueba cuelga directamente de coord");
    signal(worker[0] as i32, libc::SIGKILL);
    all_dead_soon(&pids);
    let done = running.finish();
    assert_eq!(done.code, 1, "{}", done.err);
    assert!(done.err.contains("se cerró la prueba"), "{}", done.err);
}

/// `coord` en una terminal simulada, en primer plano.
pub struct Terminal {
    pub screen: Pipe,
    keys: File,
    child: Child,
}

impl Terminal {
    pub fn open(mut command: Command) -> Terminal {
        let (mut main, mut side) = (0, 0);
        let null = std::ptr::null_mut();
        // SAFETY: `openpty` llena los dos descriptores, que pasan a tener dueño.
        let (main, side) = unsafe {
            assert_eq!(libc::openpty(&mut main, &mut side, null, null.cast(), null.cast()), 0);
            (OwnedFd::from_raw_fd(main), OwnedFd::from_raw_fd(side))
        };
        for fd in [&main, &side] {
            // SAFETY: que `coord` y las otras pruebas no los hereden.
            unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) };
        }
        let side = || Stdio::from(side.try_clone().unwrap());
        command.stdin(side()).stdout(side()).stderr(side());
        // SAFETY: solo llamadas al sistema.
        unsafe {
            command.pre_exec(|| {
                libc::setsid();
                match libc::ioctl(0, libc::TIOCSCTTY as _, 0) {
                    0 => Ok(()),
                    _ => Err(std::io::Error::last_os_error()),
                }
            })
        };
        let child = command.spawn().unwrap();
        let keys = File::from(main);
        Terminal { screen: drain(keys.try_clone().unwrap()), keys, child }
    }

    pub fn press(&mut self, keys: &str) {
        self.keys.write_all(keys.as_bytes()).unwrap();
    }

    pub fn wait(&mut self) -> i32 {
        let mut code = None;
        until("que termine coord", || {
            code = self.child.try_wait().unwrap();
            code.is_some()
        });
        code.unwrap().code().unwrap_or(-1)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn the_command_reads_the_keyboard() {
    let (url, _) = grants();
    let pc = Pc::new("keyboard", &url);
    let script = "print('nombre?', flush=True); print('hola ' + input(), flush=True)";
    let mut terminal = Terminal::open(pc.command(&["--ram", "100M", "--", "python3", "-c", script]));
    until("la pregunta", || terminal.screen.text().contains("nombre?"));
    terminal.press("mundo\n");
    until("la respuesta", || terminal.screen.text().contains("hola mundo"));
    assert_eq!(terminal.wait(), 0);
}

/// Corre `CLEANS` en una terminal y espera a que esté lista.
pub fn cleaning(pc: &Pc, mode: &str) -> (Terminal, String, Cleanup) {
    let file = pc.path("avisos");
    let terminal =
        Terminal::open(pc.command(&["--ram", "100M", "--", "python3", "-c", CLEANS, &file, mode]));
    let pid = format!("{file}.pid");
    until("la prueba", || read_pids(&pid).len() == 1);
    (terminal, file, Cleanup(read_pids(&pid)))
}

#[test]
fn control_c_lets_the_test_clean_up() {
    let (url, log) = grants();
    let pc = Pc::new("ctrl-c", &url);
    let (mut terminal, file, _cleanup) = cleaning(&pc, "limpia");
    terminal.press("\x03");
    assert_eq!(terminal.wait(), 130);
    assert_eq!(fs::read_to_string(file).unwrap_or_default(), "2", "un solo SIGINT");
    assert_eq!(bodies(&log, END)[0]["outcome"], "cancelled");
}

#[test]
fn a_second_control_c_cuts_at_once() {
    let (url, _) = grants();
    let pc = Pc::new("ctrl-c-twice", &url);
    let (mut terminal, _, cleanup) = cleaning(&pc, "sigue");
    terminal.press("\x03");
    thread::sleep(Duration::from_millis(700));
    assert_eq!(alive(&cleanup.0), 1, "tenía tiempo para limpiar");
    let start = Instant::now();
    terminal.press("\x03");
    assert_eq!(terminal.wait(), 130);
    assert!(start.elapsed() < Duration::from_secs(3), "{:?}", start.elapsed());
    assert_eq!(alive(&cleanup.0), 0);
}

#[test]
fn a_test_that_ignores_the_warning_is_cut() {
    let (url, _) = grants();
    let pc = Pc::new("ctrl-c-ignored", &url);
    let (mut terminal, _, cleanup) = cleaning(&pc, "sigue");
    let start = Instant::now();
    terminal.press("\x03");
    assert_eq!(terminal.wait(), 130);
    let took = start.elapsed().as_secs_f32();
    assert!((4.5..9.0).contains(&took), "{took}");
    assert_eq!(alive(&cleanup.0), 0);
}

#[test]
fn a_warning_only_to_coord_reaches_the_test() {
    let (url, _) = grants();
    let pc = Pc::new("term", &url);
    let file = pc.path("avisos");
    // `sh` no reenvía avisos: tienen que llegar a toda la prueba.
    let script = "python3 -c \"$0\" \"$1\" limpia; true";
    let running = pc.start(&["--ram", "100M", "--", "sh", "-c", script, CLEANS, &file]);
    until("la prueba", || read_pids(&format!("{file}.pid")).len() == 1);
    signal(running.child.id() as i32, libc::SIGTERM);
    let done = running.finish();
    assert_eq!(done.code, 130, "{}", done.err);
    assert_eq!(fs::read_to_string(file).unwrap_or_default(), "15", "un solo SIGTERM");
}

#[test]
fn nohup_is_respected() {
    let (url, _) = grants();
    let pc = Pc::new("nohup", &url);
    let ready = pc.path("lista");
    let script = "import sys,time\nopen(sys.argv[1],'w').write('1')\ntime.sleep(1)";
    let mut command = pc.command(&["--ram", "100M", "--", "python3", "-c", script, &ready]);
    // SAFETY: solo una llamada al sistema.
    unsafe {
        command.pre_exec(|| {
            libc::signal(libc::SIGHUP, libc::SIG_IGN);
            Ok(())
        })
    };
    let running = Running::new(command.spawn().unwrap());
    until("la prueba", || fs::exists(&ready).unwrap());
    signal(running.child.id() as i32, libc::SIGHUP);
    let done = running.finish();
    assert_eq!(done.code, 0, "{}", done.err);
}
