//! Lo que solo Linux permite medir o cerrar.

use std::fs::File;
use std::os::unix::process::CommandExt;

use super::unix::{Cleanup, Terminal, signal};
use super::*;

/// Un proceso en otra sesión, con 100 MB propios, cuyo intermedio ya terminó. Anota su número.
const ORPHAN: &str = "
import os, sys, time
out, after = sys.argv[1], sys.argv[2]
mid = os.fork()
if mid == 0:
    os.setsid()
    if os.fork() == 0:
        data = bytearray(os.urandom(1 << 20) * 100)
        with open(out + '.tmp', 'w') as f: f.write(str(os.getpid()))
        os.rename(out + '.tmp', out)
        time.sleep(60)
    os._exit(0)
os.waitpid(mid, 0)
while not os.path.exists(out): time.sleep(0.02)
if after == 'sigue': time.sleep(60)
sys.exit(7)
";

fn orphan(pc: &Pc, after: &str) -> (Running, Vec<u32>, Cleanup) {
    let file = pc.path("orphan");
    let running = pc.start(&["--ram", "300M", "--", "python3", "-c", ORPHAN, &file, after]);
    until("el proceso separado", || read_pids(&file).len() == 1);
    let pids = read_pids(&file);
    (running, pids.clone(), Cleanup(pids))
}

/// Cuántos quedan al terminar `coord`. Se mira y se cierran antes de leer su salida, que ellos
/// mantienen abierta.
fn left_alive(running: &mut Running, pids: &[u32]) -> usize {
    until("que termine coord", || running.child.try_wait().unwrap().is_some());
    let left = alive(pids);
    drop(Cleanup(pids.to_vec()));
    left
}

#[test]
fn orphan_counts_and_dies_when_interrupted() {
    let (url, log) = grants();
    let pc = Pc::new("orphan-stop", &url);
    let (mut running, pids, _cleanup) = orphan(&pc, "sigue");
    let before = bodies(&log, BEAT).len();
    until("tres latidos", || bodies(&log, BEAT).len() >= before + 3);
    let used = bodies(&log, BEAT).last().unwrap()["used_mb"].as_u64().unwrap();
    signal(running.child.id() as i32, libc::SIGTERM);
    let left = left_alive(&mut running, &pids);
    let done = running.finish();
    assert_eq!(done.code, 130, "{}", done.err);
    assert_eq!((used >= 100, left), (true, 0), "informó {used} MB");
}

#[test]
fn what_the_command_leaves_is_closed() {
    let (url, log) = grants();
    let pc = Pc::new("orphan-left", &url);
    let (mut running, pids, _cleanup) = orphan(&pc, "termina");
    let left = left_alive(&mut running, &pids);
    let done = running.finish();
    assert_eq!((done.code, left), (7, 0), "{}", done.err);
    assert_eq!(bodies(&log, END)[0]["exit_code"], 7);
}

/// Hace de terminal con control de trabajos: al detenerse `coord`, lo anota y un segundo después lo sigue.
const SHELL: &str = "
import os, signal, sys, time
signal.signal(signal.SIGTTOU, signal.SIG_IGN)
note, args = sys.argv[1], sys.argv[2:]
child = os.fork()
if child == 0:
    os.setpgid(0, 0)
    os.tcsetpgrp(0, os.getpid())
    signal.signal(signal.SIGTTOU, signal.SIG_DFL)
    os.execv(args[0], args)
while True:
    _, status = os.waitpid(child, os.WUNTRACED)
    if not os.WIFSTOPPED(status): sys.exit(os.waitstatus_to_exitcode(status))
    open(note, 'w').close()
    while not os.path.exists(note + '.sigue'): time.sleep(0.02)
    os.killpg(child, signal.SIGCONT)
";

#[test]
fn control_z_pauses_and_keeps_the_reservation() {
    let (url, log) = grants();
    let pc = Pc::new("ctrl-z", &url);
    let (note, ready) = (pc.path("detenida"), pc.path("lista"));
    let script = "import sys,time\nopen(sys.argv[1],'w').write('1')\nfor _ in range(50): time.sleep(0.02)";
    let coord = pc.command(&["--ram", "100M", "--", "python3", "-c", script, &ready]);
    let mut shell = Command::new("python3");
    shell.args(["-c", SHELL, &note]).arg(coord.get_program()).args(coord.get_args());
    shell.envs(coord.get_envs().filter_map(|(k, v)| Some((k, v?))));
    let mut terminal = Terminal::open(shell);
    until("la prueba", || fs::exists(&ready).unwrap());
    terminal.press("\x1a");
    until("la pausa", || fs::exists(&note).unwrap());
    let before = bodies(&log, BEAT).len();
    // Sin latidos la reserva vence. El primero pudo salir antes de la pausa.
    until("los latidos en pausa", || bodies(&log, BEAT).len() > before + 1);
    fs::write(format!("{note}.sigue"), "").unwrap();
    assert_eq!(terminal.wait(), 0);
}

#[test]
fn the_command_starts_with_clean_signals() {
    let (url, _) = grants();
    let pc = Pc::new("signals", &url);
    let done = pc.run(&["--ram", "100M", "--", "sh", "-c", "cat /proc/self/status; env"]);
    let field = |name: &str| {
        let line = done.out.lines().find(|l| l.starts_with(name)).unwrap();
        // Solo las 31 señales comunes: Docker ya entrega ignoradas dos internas.
        u64::from_str_radix(line[name.len()..].trim(), 16).unwrap() & 0x7fff_ffff
    };
    assert_eq!((field("SigBlk:"), field("SigIgn:")), (0, 0), "{}", done.out);
    assert!(!done.out.contains("COORD_WORKER"), "{}", done.out);
}

/// Lo más que informa una prueba en `python3`, después de que avisa que está lista.
fn measured(name: &str, script: &str) -> u64 {
    let (url, log) = grants();
    let pc = Pc::new(name, &url);
    let ready = pc.path("lista");
    let running = pc.start(&["--ram", "900M", "--", "python3", "-c", script, &ready]);
    until("la prueba", || fs::exists(&ready).unwrap());
    let before = bodies(&log, BEAT).len();
    until("tres latidos", || bodies(&log, BEAT).len() >= before + 3);
    let used = bodies(&log, BEAT).last().unwrap()["used_mb"].as_u64().unwrap();
    signal(running.child.id() as i32, libc::SIGTERM);
    running.finish();
    used
}

#[test]
fn shared_memory_counts_once() {
    let used = measured("shared", "
import mmap, os, sys, time
size = 100 << 20
data = mmap.mmap(-1, size)
data.write(os.urandom(1 << 20) * 100)
ends = []
for _ in range(5):
    r, w = os.pipe()
    if os.fork() == 0:
        for i in range(0, size, 4096): data[i]
        os.write(w, b'x')
        time.sleep(60)
        os._exit(0)
    ends.append(r)
for r in ends: os.read(r, 1)
open(sys.argv[1], 'w').close()
time.sleep(60)
");
    assert!((90..200).contains(&used), "informó {used} MB");
}

#[test]
fn a_protected_process_still_counts() {
    // Sin «dumpable», el sistema no deja leer el detalle de su memoria.
    let used = measured("protected", "
import ctypes, os, sys, time
data = bytearray(os.urandom(1 << 20) * 100)
ctypes.CDLL(None).prctl(4, 0, 0, 0, 0)
open(sys.argv[1], 'w').close()
time.sleep(60)
");
    assert!((100..200).contains(&used), "informó {used} MB");
}

/// `coord login` con un `xdg-open` falso que anota su número y sigue abierto.
fn login(name: &str, desktop: bool) -> (Pc, Child, String) {
    let (url, _) = server(|path, _| match path {
        "/api/v1/login" => (201, json!({
            "device_code": "d", "user_code": "WXYZ-2345", "interval": 1, "expires_in": 60,
            "verify_url": "https://tablero.example/activar?codigo=WXYZ-2345"
        })),
        _ => (202, json!({})),
    });
    let pc = Pc::new(name, &url);
    pc.write("config.json", "{}");
    pc.write("xdg-open", "#!/bin/sh\necho $$ > \"$COORD_HOME/navegador\"\nexec sleep 60\n");
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    fs::set_permissions(pc.0.join("xdg-open"), mode).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_coord"));
    command
        .args(["login", &url, "--tool", "codex"])
        .env("COORD_HOME", &pc.0)
        .env("PATH", format!("{}:{}", pc.0.display(), std::env::var("PATH").unwrap()))
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::null())
        .stdout(File::create(pc.0.join("salida")).unwrap())
        .process_group(0);
    if desktop {
        command.env("WAYLAND_DISPLAY", "wayland-0");
    }
    let child = command.spawn().unwrap();
    let out = pc.path("salida");
    until("el código", || fs::read_to_string(&out).unwrap().contains("Esperando"));
    let browser = pc.path("navegador");
    (pc, child, browser)
}

#[test]
fn the_browser_outlives_the_login() {
    let (_pc, mut child, browser) = login("login-browser", true);
    until("el navegador", || read_pids(&browser).len() == 1);
    let pids = read_pids(&browser);
    let _cleanup = Cleanup(pids.clone());
    signal(-(child.id() as i32), libc::SIGKILL);
    child.wait().unwrap();
    thread::sleep(Duration::from_millis(300));
    assert_eq!(alive(&pids), 1);
}

#[test]
fn without_a_desktop_nothing_is_opened() {
    let (_pc, mut child, browser) = login("login-ssh", false);
    thread::sleep(Duration::from_millis(700));
    let opened = read_pids(&browser);
    let _cleanup = Cleanup(opened.clone());
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(opened.is_empty());
}
