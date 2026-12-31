//! `coord monitor` contra un tablero y un `systemctl` falsos. Por ahora existe solo en Linux.
#![cfg(target_os = "linux")]

mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use support::{Log, bodies, no_server, server};

const REPORT: &str = "/api/v1/monitor";
/// Los 5 segundos entre pedidos, acortados. Así, 5 minutos son 6 segundos.
const TICK: u64 = 100;

struct Pc(PathBuf);

impl Pc {
    /// `systemctl` anota lo que le piden y falla con lo que esté en el archivo `falla`.
    fn new(name: &str, url: &str, tools: Value) -> Pc {
        let dir = std::env::temp_dir().join(format!("coord-monitor-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        let pc = Pc(dir);
        pc.write("config.json", &json!({ "url": url, "machine_id": "PC-1", "credentials": tools }).to_string());
        pc.write("bin/systemctl", "#!/bin/sh\necho \"$*\" >> \"$COORD_HOME/pedidos\"\n! grep -qs -- \"$2\" \"$COORD_HOME/falla\"\n");
        fs::set_permissions(pc.0.join("bin/systemctl"), PermissionsExt::from_mode(0o755)).unwrap();
        pc
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).unwrap();
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_coord"));
        command
            .args(args)
            .env("COORD_HOME", &self.0)
            .env("XDG_CONFIG_HOME", self.0.join("config"))
            .env("PATH", format!("{}:{}", self.0.join("bin").display(), std::env::var("PATH").unwrap()))
            .env("COORD_MONITOR_MS", TICK.to_string())
            .env_remove("AI_AGENT")
            .env_remove("CLAUDECODE")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .stdin(Stdio::null());
        command
    }

    fn run(&self, args: &[&str]) -> (i32, String) {
        let Output { status, stdout, stderr } = self.command(args).output().unwrap();
        let text = String::from_utf8_lossy(&stdout).into_owned() + &String::from_utf8_lossy(&stderr);
        (status.code().unwrap(), text)
    }

    fn unit(&self) -> PathBuf {
        self.0.join("config/systemd/user/coord-monitor.service")
    }

    fn credentials(&self) -> Value {
        let text = fs::read_to_string(self.0.join("config.json")).unwrap();
        serde_json::from_str::<Value>(&text).unwrap()["credentials"].clone()
    }

    fn asked(&self) -> String {
        fs::read_to_string(self.0.join("pedidos")).unwrap_or_default()
    }
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Service(Child);

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn until(what: &str, mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(30), "no pasó: {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn with_data(log: &Log) -> usize {
    bodies(log, REPORT).iter().filter(|b| b["host"].is_object()).count()
}

/// Un tablero que aprueba la conexión en el momento y rechaza la credencial `vieja`.
fn board() -> (String, Log) {
    server(|path, _| match path {
        "/api/v1/login" => (201, json!({
            "device_code": "d", "user_code": "WXYZ-2345", "interval": 0, "expires_in": 60,
            "verify_url": "https://tablero.example/activar"
        })),
        "/api/v1/login/token" => (200, json!({ "token": "nueva" })),
        "/api/v1/status" => (401, json!({ "message": "no" })),
        _ => (200, json!({ "live": false, "removed": true })),
    })
}

#[test]
fn installs_and_removes() {
    let (url, log) = board();
    let pc = Pc::new("install", &url, json!({ "codex": "t" }));
    let (code, text) = pc.run(&["monitor", "install"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("WXYZ-2345") && text.contains("Monitor activo"), "{text}");
    assert_eq!(bodies(&log, "/api/v1/login")[0]["tool"], "monitor");
    assert!(fs::read_to_string(pc.unit()).unwrap().contains("monitor run"));
    assert!(pc.asked().contains("--user restart coord-monitor.service"), "{}", pc.asked());
    assert_eq!(pc.credentials(), json!({ "codex": "t", "monitor": "nueva" }));
    assert!(pc.run(&["monitor", "status"]).1.contains("Monitor activo, todavía no envió datos"));
    pc.write("falla", "is-active");
    assert!(pc.run(&["monitor", "status"]).1.contains("Monitor detenido"));

    let (code, text) = pc.run(&["monitor", "remove"]);
    assert_eq!((code, text.trim()), (0, "Monitor quitado de esta PC."));
    assert_eq!(bodies(&log, "/api/v1/monitor/remove").len(), 1);
    assert!(!pc.unit().exists() && !pc.0.join("monitor.json").exists());
    assert_eq!(pc.credentials(), json!({ "codex": "t" }));
    assert!(pc.run(&["monitor", "status"]).1.contains("Monitor apagado"));
}

#[test]
fn activates_again_after_being_revoked() {
    // El tablero ya no acepta la credencial guardada.
    let (url, _) = board();
    let pc = Pc::new("again", &url, json!({ "monitor": "vieja" }));
    pc.write("monitor.json", r#"{"sent_at":1,"rejected":true}"#);
    fs::create_dir_all(pc.unit().parent().unwrap()).unwrap();
    fs::write(pc.unit(), "").unwrap();
    assert!(pc.run(&["monitor", "status"]).1.contains("ya no acepta"));
    assert_eq!(pc.run(&["monitor", "install"]).0, 0);
    assert_eq!(pc.credentials()["monitor"], "nueva");
    assert!(pc.run(&["monitor", "status"]).1.contains("Monitor activo"));
}

#[test]
fn leaves_nothing_when_it_cannot_be_installed() {
    let refused = server(|path, _| match path {
        "/api/v1/login" => (201, json!({
            "device_code": "d", "user_code": "WXYZ-2345", "interval": 0, "expires_in": 60, "verify_url": "x"
        })),
        _ => (403, json!({ "message": "no" })),
    });
    for (name, fails, url, says) in [
        ("no-systemd", "show-environment", Some(refused.0.clone()), "no está disponible"),
        ("no-board", "nada", None, "coord login"),
        ("refused", "nada", Some(refused.0.clone()), "rechazó"),
        ("no-start", "restart", Some(board().0), "No quedó nada instalado"),
    ] {
        let pc = Pc::new(name, "", json!({}));
        pc.write("config.json", &json!({ "url": url }).to_string());
        pc.write("falla", fails);
        let (code, text) = pc.run(&["monitor", "install"]);
        assert_eq!(code, 1, "{name}: {text}");
        assert!(text.contains(says), "{name}: {text}");
        assert!(!pc.unit().exists(), "{name}");
    }
}

#[test]
fn removes_without_network() {
    let pc = Pc::new("offline", &no_server(), json!({ "monitor": "t" }));
    let (code, text) = pc.run(&["monitor", "remove"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("Falta quitarlo en el tablero"), "{text}");
    assert_eq!(pc.credentials(), json!({}));
}

#[test]
fn reports_at_the_start_and_then_only_asks() {
    let (url, log) = server(|_, _| (200, json!({ "live": false })));
    let pc = Pc::new("pace", &url, json!({ "monitor": "t" }));
    let _service = Service(pc.command(&["monitor", "run"]).spawn().unwrap());
    let start = Instant::now();
    until("el segundo envío", || with_data(&log) >= 2);
    // 60 pedidos de 100 ms, más lo que tarda en medir.
    assert!((5.5..15.0).contains(&start.elapsed().as_secs_f32()), "{:?}", start.elapsed());
    let all = bodies(&log, REPORT);
    assert!(all[0]["host"].is_object() && all.iter().filter(|b| **b == json!({})).count() > 20);
    assert!(pc.0.join("monitor.json").exists());
}

#[test]
fn reports_all_the_time_while_someone_looks() {
    let (url, log) = server(|_, before| (200, json!({ "live": before < 3 })));
    let pc = Pc::new("live", &url, json!({ "monitor": "t" }));
    let _service = Service(pc.command(&["monitor", "run"]).spawn().unwrap());
    until("volver a preguntar", || bodies(&log, REPORT).len() > 8);
    assert_eq!(with_data(&log), 4);
}

#[test]
fn waits_after_a_failure_and_then_reports() {
    let (url, log) = server(|_, before| if before == 1 { (500, json!({})) } else { (200, json!({ "live": false })) });
    let pc = Pc::new("failure", &url, json!({ "monitor": "t" }));
    let _service = Service(pc.command(&["monitor", "run"]).spawn().unwrap());
    until("el fallo", || bodies(&log, REPORT).len() >= 2);
    let start = Instant::now();
    until("el reintento", || bodies(&log, REPORT).len() >= 3);
    assert!(start.elapsed() > Duration::from_millis(TICK * 5), "{:?}", start.elapsed());
    assert!(bodies(&log, REPORT)[2]["host"].is_object(), "vuelve con datos");
}

#[test]
fn stops_well_when_rejected() {
    let (url, _) = server(|_, _| (401, json!({ "message": "no" })));
    let pc = Pc::new("rejected", &url, json!({ "monitor": "t" }));
    // Con 0, `systemd` no lo vuelve a lanzar.
    assert_eq!(pc.run(&["monitor", "run"]).0, 0);
    assert!(fs::read_to_string(pc.0.join("monitor.json")).unwrap().contains("\"rejected\": true"));
}

#[test]
fn agents_do_not_notice_it() {
    let mut answers = Vec::new();
    for tools in [json!({ "codex": "t" }), json!({ "codex": "t", "monitor": "m" })] {
        let (url, _) = server(|_, _| (200, json!({ "stations": [], "leases": [] })));
        let pc = Pc::new("agents", &url, tools);
        let (code, text) = pc.run(&["status"]);
        assert_eq!(code, 0, "{text}");
        answers.push(text.lines().next().unwrap().split(" como ").nth(1).unwrap().to_string());
    }
    assert_eq!(answers[0], answers[1]);
}

#[test]
fn groups_what_a_test_runs_and_never_sends_arguments() {
    let (url, log) = server(|path, _| match path {
        "/api/v1/leases" => (201, json!({ "id": 9, "status": "running" })),
        _ => (200, json!({ "live": true, "status": "running" })),
    });
    let pc = Pc::new("groups", &url, json!({ "monitor": "t", "claude-code": "t" }));
    fs::create_dir_all(pc.0.join("sessions")).unwrap();
    pc.write("sessions/s.json", &json!({
        "who": { "root": "demo-app", "section": "backend", "session": "s" }, "tool": "claude-code"
    }).to_string());
    let script = "const d=Buffer.alloc(150<<20,1);setTimeout(()=>{},60000)";
    let mut test = pc.command(&["run", "--ram", "300M", "--", "node", "-e", script, "clave-secreta"]);
    test.env("CLAUDECODE", "1").env("CLAUDE_CODE_SESSION_ID", "s").stdout(Stdio::null()).stderr(Stdio::null());
    let _test = Service(test.spawn().unwrap());
    let mut outside = Command::new("node");
    let _outside = Service(outside.args(["-e", script]).stdin(Stdio::null()).spawn().unwrap());
    let _service = Service(pc.command(&["monitor", "run"]).spawn().unwrap());
    let line = |group: &str| {
        let last = bodies(&log, REPORT).into_iter().rfind(|b| b["tasks"].is_array())?;
        let tasks = last["tasks"].as_array()?.clone();
        tasks.into_iter().find(|t| t["name"] == "node" && t["group"] == group && t["ram_mb"].as_u64() >= Some(150))
    };
    until("las dos líneas de node", || line("tests").is_some() && line("apps").is_some());
    let sent = format!("{:?}", bodies(&log, REPORT));
    assert!(!sent.contains("clave-secreta") && !sent.contains("setTimeout"));
    assert!(sent.contains("disk_free_mb"));
}
