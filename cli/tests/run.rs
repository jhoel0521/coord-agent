//! `coord run` contra un tablero falso. La poca RAM siempre se simula.

mod support;

use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use support::{Log, bodies, no_server, server};

#[cfg(target_os = "linux")]
#[path = "run/linux.rs"]
mod linux;
#[cfg(target_os = "macos")]
#[path = "run/macos.rs"]
mod macos;
#[cfg(unix)]
#[path = "run/unix.rs"]
mod unix;

const BEAT_MS: u64 = 150;

const RESERVE: &str = "/api/v1/leases";
const BEAT: &str = "/api/v1/leases/9/beat";
const END: &str = "/api/v1/leases/9/end";

fn state(status: &str, kill: bool) -> Value {
    json!({ "id": 9, "status": status, "reason": "faltan 512 MB de RAM", "position": 1, "kill": kill })
}

/// Un tablero que da cupo en el momento y deja todo en marcha.
fn grants() -> (String, Log) {
    server(|path, _| match path {
        RESERVE => (201, state("running", false)),
        BEAT => (200, state("running", false)),
        _ => (200, json!({})),
    })
}

/// Una PC de mentira: `COORD_HOME` propio y la RAM libre que se quiera.
struct Pc(PathBuf);

impl Pc {
    fn new(name: &str, url: &str) -> Pc {
        let dir = std::env::temp_dir().join(format!("coord-run-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sessions")).unwrap();
        let pc = Pc(dir);
        pc.write("config.json", &json!({
            "url": url, "machine_id": "PC-1", "credentials": { "claude-code": "t" }
        }).to_string());
        pc.write("sessions/s-test.json", &json!({
            "who": { "root": "demo-app", "section": "backend", "session": "s-test" },
            "tool": "claude-code"
        }).to_string());
        pc.free_ram(1_000_000);
        pc
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).unwrap();
    }

    fn free_ram(&self, mb: u64) {
        self.write("ram", &mb.to_string());
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_coord"));
        command
            .arg("run")
            .args(args)
            .env_remove("AI_AGENT")
            .env("CLAUDECODE", "1")
            .env("CLAUDE_CODE_SESSION_ID", "s-test")
            .env("COORD_HOME", &self.0)
            .env("COORD_BEAT_MS", BEAT_MS.to_string())
            .env("COORD_SIM_RAM_FILE", self.0.join("ram"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    fn start(&self, args: &[&str]) -> Running {
        Running::new(self.command(args).spawn().unwrap())
    }

    fn run(&self, args: &[&str]) -> Done {
        self.start(args).finish()
    }
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Running {
    child: Child,
    out: Pipe,
    err: Pipe,
}

struct Done {
    code: i32,
    out: String,
    err: String,
}

/// Una salida que se puede leer mientras `coord` sigue en marcha.
struct Pipe {
    bytes: Arc<Mutex<Vec<u8>>>,
    reader: thread::JoinHandle<()>,
}

impl Pipe {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes.lock().unwrap()).into_owned()
    }

    fn finish(self) -> String {
        self.reader.join().unwrap();
        String::from_utf8_lossy(&self.bytes.lock().unwrap()).into_owned()
    }
}

fn drain(mut pipe: impl Read + Send + 'static) -> Pipe {
    let bytes: Arc<Mutex<Vec<u8>>> = Default::default();
    let sink = bytes.clone();
    let reader = thread::spawn(move || {
        let mut chunk = [0; 4096];
        while let Ok(read @ 1..) = pipe.read(&mut chunk) {
            sink.lock().unwrap().extend_from_slice(&chunk[..read]);
        }
    });
    Pipe { bytes, reader }
}

impl Running {
    fn new(mut child: Child) -> Running {
        let out = drain(child.stdout.take().unwrap());
        let err = drain(child.stderr.take().unwrap());
        Running { child, out, err }
    }

    fn finish(mut self) -> Done {
        let start = Instant::now();
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status;
            }
            if start.elapsed() > Duration::from_secs(20) {
                let _ = self.child.kill();
                panic!("coord no terminó");
            }
            thread::sleep(Duration::from_millis(20));
        };
        Done { code: status.code().unwrap_or(-1), out: self.out.finish(), err: self.err.finish() }
    }
}

/// Un comando de `node` que dura lo que se diga.
fn sleeps(ms: u64) -> String {
    format!("setTimeout(()=>{{}},{ms})")
}

/// Anota su número de proceso en el archivo y sigue 60 segundos.
const STAYS: &str = "require('fs').writeFileSync(process.argv[1],String(process.pid));setTimeout(()=>{},60000)";

/// El hijo lanza un nieto directo y otro que queda huérfano; todos anotan su número.
/// Van `detached` porque `node` ya mata por su cuenta a los que no lo son.
const TREE: &str = "
const {spawn} = require('child_process'), fs = require('fs'), out = process.argv[1];
const wait = () => spawn(process.execPath, ['-e', 'setTimeout(()=>{},60000)'], {stdio: 'ignore', detached: true});
const note = pid => fs.appendFileSync(out, pid + '\\n');
note(process.pid);
note(wait().pid);
const mid = `const g=require('child_process').spawn(process.execPath,['-e','setTimeout(()=>{},60000)'],{stdio:'ignore',detached:true});require('fs').appendFileSync(process.argv[1],g.pid+'\\\\n');g.unref();process.exit(0)`;
spawn(process.execPath, ['-e', mid, out], {stdio: 'ignore'});
setTimeout(() => {}, 60000);
";

/// Cuántos de los procesos de `TREE` tiene que cerrar `coord`. En Mac puede escaparse el huérfano,
/// que se separó antes de que `coord` lo viera.
fn known() -> usize {
    if cfg!(target_os = "macos") { 2 } else { 3 }
}

fn until(what: &str, mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(30), "no pasó: {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn read_pids(path: &str) -> Vec<u32> {
    fs::read_to_string(path).unwrap_or_default().lines().filter_map(|l| l.trim().parse().ok()).collect()
}

fn alive(pids: &[u32]) -> usize {
    let mut system = sysinfo::System::new().expect("medir");
    system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    pids.iter()
        .filter_map(|pid| system.process(sysinfo::Pid::from_u32(*pid)))
        // En Linux, un huérfano muerto puede figurar un momento como zombi.
        .filter(|p| p.status() != sysinfo::ProcessStatus::Zombie)
        .count()
}

#[test]
fn runs_at_once_and_releases() {
    let (url, log) = grants();
    let pc = Pc::new("at-once", &url);
    let done = pc.run(&["--ram", "100M", "--sub", "e2e", "--", "node", "-e", "console.log('hola')"]);
    assert_eq!((done.code, done.out.as_str()), (0, "hola\n"), "{}", done.err);
    assert!(done.err.lines().all(|l| l.starts_with("coord: ")), "{}", done.err);
    let asked = &bodies(&log, RESERVE)[0];
    assert_eq!(asked["who"]["section"], "backend");
    assert_eq!((asked["ram_mb"].as_u64(), asked["cpu"].as_u64()), (Some(100), Some(1)));
    assert_eq!((asked["sub"].as_str(), asked["host"]["os"].as_str()), (Some("e2e"), Some(std::env::consts::OS)));
    assert_eq!(asked["label"], "node -e console.log('hola')");
    let end = &bodies(&log, END)[0];
    assert_eq!((end["outcome"].as_str(), end["exit_code"].as_i64()), (Some("finished"), Some(0)));
}

#[test]
fn waits_its_turn_and_then_runs() {
    let (url, log) = server(|path, before| match path {
        RESERVE => (201, state("queued", false)),
        BEAT if before < 2 => (200, state("queued", false)),
        BEAT => (200, state("running", false)),
        _ => (200, json!({})),
    });
    let pc = Pc::new("queue", &url);
    let done = pc.run(&["--ram", "100M", "--", "node", "-e", "console.log('paso')"]);
    assert_eq!((done.code, done.out.as_str()), (0, "paso\n"), "{}", done.err);
    let line = "coord: en cola, lugar 1 (número 9): faltan 512 MB de RAM";
    assert_eq!(done.err.matches(line).count(), 1, "{}", done.err);
    assert!(bodies(&log, BEAT).len() >= 3);
    assert!(bodies(&log, BEAT)[0]["used_mb"].is_u64());
}

#[test]
fn gives_up_after_wait() {
    let (url, log) = server(|path, _| match path {
        RESERVE => (201, state("queued", false)),
        BEAT => (200, state("queued", false)),
        _ => (200, json!({})),
    });
    let pc = Pc::new("wait", &url);
    let marker = pc.path("ran");
    let done = pc.run(&["--ram", "100M", "--wait", "1s", "--", "node", "-e", STAYS, &marker]);
    assert_eq!(done.code, 75, "{}", done.err);
    assert!(read_pids(&marker).is_empty());
    assert_eq!(bodies(&log, END)[0]["outcome"], "cancelled");
}

#[test]
fn keeps_the_exit_code() {
    let (url, log) = grants();
    let pc = Pc::new("seven", &url);
    let done = pc.run(&["--ram", "100M", "--", "node", "-e", "process.exit(7)"]);
    assert_eq!(done.code, 7, "{}", done.err);
    assert_eq!(bodies(&log, END)[0]["exit_code"], 7);
}

#[test]
fn unknown_command_reserves_nothing() {
    let (url, log) = grants();
    let pc = Pc::new("missing", &url);
    let done = pc.run(&["--ram", "100M", "--", "no-existe-este-comando"]);
    assert_eq!(done.code, 127, "{}", done.err);
    assert!(done.err.contains("no-existe-este-comando"));
    assert!(log.lock().unwrap().is_empty());
}

#[cfg(windows)]
#[test]
fn finds_cmd_scripts() {
    let (url, _) = grants();
    let pc = Pc::new("pnpm", &url);
    // El archivo sin extensión es para `sh` y no se puede lanzar desde Windows.
    pc.write("prueba", "#!/bin/sh\n");
    pc.write("prueba.cmd", "@echo desde-cmd %1\r\n@exit /b 3\r\n");
    let done = pc.run(&["--ram", "100M", "--", &pc.path("prueba"), "ok"]);
    assert_eq!((done.code, done.out.trim()), (3, "desde-cmd ok"), "{}", done.err);
    let done = pc.run(&["--ram", "100M", "--", "npm", "--version"]);
    assert_eq!(done.code, 0, "{}", done.err);
    assert!(done.out.starts_with(|c: char| c.is_ascii_digit()), "{}", done.out);
}

#[test]
fn server_cuts_the_test() {
    let (url, log) = server(|path, before| match path {
        RESERVE => (201, state("running", false)),
        BEAT => (200, state(if before < 2 { "running" } else { "killed" }, before >= 2)),
        _ => (200, json!({})),
    });
    let pc = Pc::new("kill", &url);
    let pids = pc.path("pids");
    // Con 50 MB propios: el programa `node` se comparte con las otras pruebas.
    let script = format!("globalThis.data=Buffer.alloc(50<<20,1);{STAYS}");
    let done = pc.run(&["--ram", "1M", "--", "node", "-e", &script, &pids]);
    assert_eq!(done.code, 137, "{}", done.err);
    assert!(done.err.contains("reservó 1 MB y usaba "), "{}", done.err);
    assert_eq!(alive(&read_pids(&pids)), 0);
    let end = &bodies(&log, END)[0];
    assert_eq!(end["outcome"], "killed");
    // La medida incluye a los descendientes.
    assert!(end["peak_mb"].as_u64().unwrap() > 50, "{end}");
}

#[test]
fn released_by_the_person_keeps_running() {
    let (url, log) = server(|path, _| match path {
        RESERVE => (201, state("running", false)),
        BEAT => (200, state("cancelled", false)),
        _ => (200, json!({})),
    });
    let pc = Pc::new("released", &url);
    let ends = pc.path("termina");
    let script = "setInterval(()=>require('fs').existsSync(process.argv[1])&&process.exit(0),20)";
    let running = pc.start(&["--ram", "100M", "--", "node", "-e", script, &ends]);
    until("el aviso", || running.err.text().contains("liberó la reserva"));
    // Varios latidos después, sigue corriendo y ya no late.
    thread::sleep(Duration::from_millis(BEAT_MS * 5));
    fs::write(&ends, "").unwrap();
    let done = running.finish();
    assert_eq!(done.code, 0, "{}", done.err);
    assert_eq!((bodies(&log, BEAT).len(), bodies(&log, END).len()), (1, 0));
}

#[test]
fn released_while_queued() {
    let (url, _) = server(|path, _| match path {
        RESERVE => (201, state("queued", false)),
        BEAT => (200, state("cancelled", false)),
        _ => (200, json!({})),
    });
    let pc = Pc::new("released-queued", &url);
    let done = pc.run(&["--ram", "100M", "--", "node", "-e", "console.log('no')"]);
    assert_eq!((done.code, done.out.as_str()), (75, ""), "{}", done.err);
}

#[test]
fn never_fits() {
    let (url, _) = server(|_, _| (422, json!({ "message": "esta PC no tiene tanta RAM" })));
    let pc = Pc::new("never", &url);
    let done = pc.run(&["--ram", "100M", "--", "node", "-e", "console.log('no')"]);
    assert_eq!((done.code, done.out.as_str()), (1, ""), "{}", done.err);
    assert!(done.err.contains("esta PC no tiene tanta RAM"));

    let pc = Pc::new("never-offline", &no_server());
    let done = pc.run(&["--ram", "99999G", "--", "node", "-e", "console.log('no')"]);
    assert_eq!((done.code, done.out.as_str()), (1, ""), "{}", done.err);
}

#[test]
fn without_server_runs_one_at_a_time() {
    let pc = Pc::new("offline", &no_server());
    // Sin `coord start`: tampoco hay sesión guardada.
    fs::remove_file(pc.0.join("sessions/s-test.json")).unwrap();
    let script = "const fs=require('fs');const a=Date.now();setTimeout(()=>fs.writeFileSync(process.argv[1],a+' '+Date.now()),900)";
    let files = [pc.path("a"), pc.path("b")];
    let running: Vec<Running> =
        files.iter().map(|f| pc.start(&["--ram", "100M", "--", "node", "-e", script, f])).collect();
    for done in running.into_iter().map(Running::finish) {
        assert_eq!(done.code, 0, "{}", done.err);
        assert!(done.err.contains("no se pudo registrar la reserva"), "{}", done.err);
        assert!(done.err.contains("coord start --section"), "{}", done.err);
    }
    let mut times: Vec<(u64, u64)> = files
        .iter()
        .map(|f| {
            let text = fs::read_to_string(f).unwrap();
            let (a, b) = text.split_once(' ').unwrap();
            (a.parse().unwrap(), b.parse().unwrap())
        })
        .collect();
    times.sort();
    assert!(times[1].0 >= times[0].1, "se superpusieron: {times:?}");
}

#[test]
fn without_server_waits_for_free_ram() {
    let pc = Pc::new("offline-ram", &no_server());
    pc.free_ram(3100);
    let done = pc.run(&["--ram", "100M", "--wait", "1s", "--", "node", "-e", "console.log('no')"]);
    assert_eq!((done.code, done.out.as_str()), (75, ""), "{}", done.err);
    assert!(done.err.contains("hacen falta 3172 MB"), "{}", done.err);

    // Aunque venza en el primer intento, dice por qué.
    let done = pc.run(&["--ram", "100M", "--wait", "0s", "--", "node", "-e", "console.log('no')"]);
    assert!(done.code == 75 && done.err.contains("hacen falta 3172 MB"), "{} {}", done.code, done.err);

    let running = pc.start(&["--ram", "100M", "--", "node", "-e", "console.log('si')"]);
    thread::sleep(Duration::from_millis(600));
    pc.free_ram(3172);
    let done = running.finish();
    assert_eq!((done.code, done.out.as_str()), (0, "si\n"), "{}", done.err);
}

#[test]
fn without_credential_or_station() {
    let (url, log) = grants();
    let pc = Pc::new("no-login", &url);
    pc.write("config.json", &json!({ "url": url }).to_string());
    let done = pc.run(&["--ram", "100M", "--", "node", "-e", "process.exit(3)"]);
    assert_eq!(done.code, 3, "{}", done.err);
    assert!(done.err.contains("coord login"), "{}", done.err);
    assert!(log.lock().unwrap().is_empty());

    let (url, _) = server(|_, _| (404, json!({ "message": "Esta sesión no tiene puesto" })));
    let pc = Pc::new("no-station", &url);
    let done = pc.run(&["--ram", "100M", "--", "node", "-e", "process.exit(3)"]);
    assert_eq!(done.code, 3, "{}", done.err);
    assert!(done.err.contains("coord start --section"), "{}", done.err);
}

#[test]
fn leaves_the_queue_after_three_failed_beats() {
    let (url, log) = server(|path, _| match path {
        RESERVE => (201, state("queued", false)),
        _ => (500, json!({})),
    });
    let pc = Pc::new("queue-offline", &url);
    let done = pc.run(&["--ram", "100M", "--", "node", "-e", "console.log('solo')"]);
    assert_eq!((done.code, done.out.as_str()), (0, "solo\n"), "{}", done.err);
    assert_eq!(bodies(&log, BEAT).len(), 3, "{}", done.err);
}

/// El tablero deja de contestar con la prueba en marcha y la PC casi sin RAM.
fn silent_and_low(name: &str, ram: &str) -> (Done, usize) {
    let (url, log) = server(|path, _| match path {
        RESERVE => (201, state("running", false)),
        _ => (500, json!({})),
    });
    let pc = Pc::new(name, &url);
    pc.free_ram(500);
    let done = pc.run(&["--ram", ram, "--", "node", "-e", &sleeps(15000)]);
    let beats = bodies(&log, BEAT).len();
    (done, beats)
}

#[test]
fn low_memory_without_server() {
    // Se pasó de lo reservado: se corta a la segunda lectura.
    let (over, over_beats) = silent_and_low("low-over", "1M");
    assert_eq!(over.code, 137, "{}", over.err);
    // Dentro de lo reservado: dos lecturas más antes de cortar.
    let (within, within_beats) = silent_and_low("low-within", "2000M");
    assert_eq!(within.code, 137, "{}", within.err);
    assert!(over_beats <= 2 && within_beats >= 3, "{over_beats} y {within_beats}");
}

#[test]
fn one_failed_beat_does_not_cut() {
    let (url, log) = server(|path, before| match path {
        RESERVE => (201, state("running", false)),
        BEAT if before == 5 => (500, json!({})),
        _ => (200, state("running", false)),
    });
    let pc = Pc::new("one-failure", &url);
    pc.free_ram(500);
    let waits = "const f=require('fs');setInterval(()=>f.existsSync(process.argv[1])&&process.exit(0),20)";
    let running = pc.start(&["--ram", "2000M", "--", "node", "-e", waits, &pc.path("listo")]);
    until("seguir después del fallo", || bodies(&log, BEAT).len() > 8);
    pc.write("listo", "");
    let done = running.finish();
    assert_eq!(done.code, 0, "{}", done.err);
}

#[test]
fn the_server_decides_while_it_answers() {
    let (url, _) = grants();
    let pc = Pc::new("low-server", &url);
    pc.free_ram(500);
    let done = pc.run(&["--ram", "1M", "--", "node", "-e", &sleeps(2500)]);
    assert_eq!(done.code, 0, "{}", done.err);
}

#[test]
fn killing_coord_kills_everything() {
    let (url, _) = grants();
    let pc = Pc::new("abrupt", &url);
    let file = pc.path("pids");
    let mut running = pc.start(&["--ram", "100M", "--", "node", "-e", TREE, &file]);
    until("los tres procesos", || read_pids(&file).len() == 3);
    let mut pids = read_pids(&file);
    // El hijo, el nieto directo y el nieto huérfano.
    assert_eq!(alive(&pids), 3);
    #[cfg(unix)]
    let _cleanup = unix::Cleanup(pids.clone());
    pids.truncate(known());
    // En Mac se los busca cada medio segundo.
    thread::sleep(Duration::from_millis(1000));
    running.child.kill().unwrap();
    let start = Instant::now();
    until("que mueran todos", || alive(&pids) == 0);
    assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());
}

/// Lo que llega cuando la persona o la herramienta interrumpen a `coord`.
fn interrupt(child: &Child) {
    #[cfg(windows)]
    {
        unsafe extern "system" {
            fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
        }
        // 1 es Ctrl+Break, que se puede mandar a un solo grupo de procesos.
        assert_ne!(unsafe { GenerateConsoleCtrlEvent(1, child.id()) }, 0);
    }
    #[cfg(unix)]
    assert!(Command::new("kill").arg(child.id().to_string()).status().unwrap().success());
}

#[test]
fn interrupted_coord_stops_the_test() {
    let (url, log) = grants();
    let pc = Pc::new("interrupt", &url);
    let file = pc.path("pids");
    let mut command = pc.command(&["--ram", "100M", "--", "node", "-e", STAYS, &file]);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x200);
    let running = Running::new(command.spawn().unwrap());
    until("la prueba", || read_pids(&file).len() == 1);
    interrupt(&running.child);
    let done = running.finish();
    assert_eq!(done.code, 130, "{}", done.err);
    assert_eq!(alive(&read_pids(&file)), 0);
    assert_eq!(bodies(&log, END)[0]["outcome"], "cancelled");
}

/// Corre una prueba que sigue hasta que ya pidió partirla dos veces y devuelve sus avisos.
/// Los 5 minutos se acortan a 1,5 s: con la PC ocupada, medir puede tardar casi un segundo.
fn long_test(pc: &Pc) -> Vec<String> {
    let script = "console.log('hola');const f=require('fs');\
        setInterval(()=>f.existsSync(process.argv[1])&&process.exit(7),20)";
    let listo = pc.path("listo");
    let mut command = pc.command(&["--ram", "100M", "--", "node", "-e", script, &listo]);
    command.env("COORD_NOTICE_MS", "1500").env("COORD_BEAT_MS", "500");
    let running = Running::new(command.spawn().unwrap());
    until("pedir dos veces que se parta", || running.err.text().matches("Pártala").count() >= 2);
    pc.write("listo", "");
    let done = running.finish();
    // Los avisos no cambian la salida ni el código del comando.
    assert_eq!((done.code, done.out.as_str()), (7, "hola\n"), "{}", done.err);
    let notices: Vec<String> =
        done.err.lines().filter(|l| l.starts_with("coord: la prueba lleva ")).map(String::from).collect();
    // Con la PC ocupada puede saltarse algún aviso; los que salen dicen el tiempo cumplido.
    let minutes: Vec<u64> = notices
        .iter()
        .map(|l| l["coord: la prueba lleva ".len()..].split(' ').next().unwrap().parse().unwrap())
        .collect();
    assert!(minutes[0] < 30 && minutes.windows(2).all(|w| w[0] < w[1]), "{}", done.err);
    for (line, minutes) in notices.iter().zip(minutes) {
        assert_eq!(minutes % 5, 0, "{line}");
        assert_eq!(line.contains("Pártala"), minutes >= 30, "{line}");
    }
    notices
}

#[test]
fn two_heavy_ones_with_a_place_run_together() {
    let (url, _) = grants();
    let pc = Pc::new("heavy", &url);
    let start = |name: &str| {
        let file = pc.path(name);
        let script = format!("require('fs').writeFileSync({file:?},'');setTimeout(()=>{{}},60000)");
        pc.start(&["--ram", "8G", "--cpu", "64", "--", "node", "-e", &script])
    };
    let mut both = [start("a"), start("b")];
    until("las dos en marcha", || ["a", "b"].iter().all(|n| pc.0.join(n).exists()));
    for running in &mut both {
        assert!(running.child.try_wait().unwrap().is_none());
        running.child.kill().unwrap();
        running.child.wait().unwrap();
    }
}

#[test]
fn looks_at_the_disk_before_running() {
    let (url, log) = grants();
    let pc = Pc::new("disk", &url);
    let with = |free: &str| {
        let mut command = pc.command(&["--ram", "1G", "--", "node", "-e", "console.log('corrió')"]);
        Running::new(command.env("COORD_SIM_DISK_MB", free).spawn().unwrap()).finish()
    };
    let enough = with("6144");
    assert!(enough.code == 0 && !enough.err.contains("disco"), "{}", enough.err);
    let little = with("4096");
    assert!(little.code == 0 && little.out.contains("corrió"), "{}", little.err);
    assert_eq!(little.err.matches("quedan 4,0 GB libres").count(), 1, "{}", little.err);
    let reserved = bodies(&log, RESERVE).len();
    let none = with("512");
    assert!(none.code == 75 && none.out.is_empty(), "{} {}", none.code, none.err);
    assert!(none.err.contains("quedan 0,5 GB libres"), "{}", none.err);
    assert_eq!(bodies(&log, RESERVE).len(), reserved, "sin espacio no pide lugar");
}

#[test]
fn sends_the_key_and_says_how_much_it_used() {
    let (url, log) = server(|path, _| match path {
        RESERVE => (201, state("running", false)),
        BEAT => (200, state("running", false)),
        _ => (200, json!({ "suggested_mb": 512 })),
    });
    let pc = Pc::new("summary", &url);
    let script = sleeps(1500);
    let done = pc.run(&["--ram", "4G", "--", "node", "-e", &script]);
    assert!(done.err.contains("de los 4,0 GB que pidió (sin contar Docker); la próxima vez puede pedir 0,5 GB"), "{}", done.err);
    pc.run(&["--ram", "1G", "--label", "otro", "--", "node", "-e", &script]);
    pc.run(&["--ram", "4G", "--", "node", "-e", "0"]);
    let keys: Vec<_> = bodies(&log, RESERVE).iter().map(|b| b["command_key"].as_str().unwrap().to_string()).collect();
    assert!(keys[0].len() == 64 && keys[0] == keys[1] && keys[0] != keys[2], "{keys:?}");

    let alone = Pc::new("summary-alone", &no_server()).run(&["--ram", "4G", "--", "node", "-e", &script]);
    assert!(alone.err.contains("(sin contar Docker)") && !alone.err.contains("la próxima vez"), "{}", alone.err);
}

#[test]
fn tells_progress_and_how_many_wait() {
    let (url, _) = server(|path, _| {
        let mut reply = state("running", false);
        reply["waiting"] = 2.into();
        match path {
            RESERVE => (201, reply),
            BEAT => (200, reply),
            _ => (200, json!({})),
        }
    });
    let notices = long_test(&Pc::new("progress", &url));
    assert!(notices.last().unwrap().contains("esperan 2 más. Pártala"), "{notices:?}");
}

#[test]
fn tells_progress_when_the_server_does_not_count() {
    let (url, _) = grants();
    let notices = long_test(&Pc::new("progress-old", &url));
    assert!(notices.iter().all(|l| !l.contains("esper")), "{notices:?}");
}

#[test]
fn tells_progress_without_server() {
    let notices = long_test(&Pc::new("progress-offline", &no_server()));
    assert!(notices.iter().all(|l| !l.contains("esper")), "{notices:?}");
}

#[test]
fn shows_its_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_coord")).arg("--version").output().unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), concat!("coord ", env!("CARGO_PKG_VERSION")));
}
