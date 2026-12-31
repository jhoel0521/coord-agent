//! `coord wait` contra un tablero falso.

mod support;

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use support::{Log, bodies, server};

const ANSWERS: &str = "/api/v1/answers";
/// Los 5 segundos entre consultas, acortados. Así, 12 horas son 17 segundos.
const TICK: u64 = 2;
const HINT: &str = "Deje corriendo en segundo plano: coord wait";

/// Lo que contesta el tablero, que cada prueba cambia mientras corre.
type Reply = Arc<Mutex<(u16, Value)>>;

struct Pc {
    dir: PathBuf,
    reply: Reply,
    log: Log,
    tick: u64,
}

fn answers(pending: u64, at: &[(u64, &str)]) -> Value {
    let list: Vec<_> = at
        .iter()
        .map(|(id, at)| json!({ "id": id, "question": "¿Color?", "answer": "Azul", "answered_at": at }))
        .collect();
    json!({ "answers": list, "pending": pending })
}

impl Pc {
    fn new(name: &str, status: u16, body: Value) -> Pc {
        let dir = std::env::temp_dir().join(format!("coord-wait-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sessions")).unwrap();
        let reply: Reply = Arc::new(Mutex::new((status, body)));
        let says = reply.clone();
        let (url, log) = server(move |path, _| match path {
            ANSWERS => says.lock().unwrap().clone(),
            "/api/v1/decisions" => (201, json!({ "id": 5, "status": "pending" })),
            _ => (200, json!({ "answers": [], "station": { "goal": "x" } })),
        });
        fs::write(dir.join("config.json"), json!({
            "url": url, "machine_id": "PC-1", "credentials": { "claude-code": "t", "codex": "t" }
        }).to_string()).unwrap();
        let pc = Pc { dir, reply, log, tick: 50 };
        pc.shown(json!({}));
        pc
    }

    fn says(&self, status: u16, body: Value) {
        *self.reply.lock().unwrap() = (status, body);
    }

    /// Las respuestas que la sesión ya mostró.
    fn shown(&self, answers: Value) {
        fs::write(self.session(), json!({
            "who": { "root": "demo-app", "section": "backend", "session": "s" },
            "tool": "claude-code", "answers": answers
        }).to_string()).unwrap();
    }

    fn session(&self) -> PathBuf {
        self.dir.join("sessions/s.json")
    }

    fn command(&self, args: &[&str], claude: u32) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_coord"));
        command
            .args(args)
            .current_dir(&self.dir)
            .env_remove("AI_AGENT")
            .env("CLAUDECODE", "1")
            .env("CLAUDE_CODE_SESSION_ID", "s")
            .env("CLAUDE_PID", claude.to_string())
            .env("COORD_HOME", &self.dir)
            .env("COORD_WAIT_MS", self.tick.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    fn start(&self) -> Waiting {
        Waiting(self.command(&["wait"], std::process::id()).spawn().unwrap())
    }

    fn run(&self, args: &[&str]) -> (i32, String) {
        finish(self.command(args, std::process::id()).spawn().unwrap())
    }

    fn asked(&self) -> usize {
        bodies(&self.log, ANSWERS).len()
    }

    fn until_asked(&self, more: usize) {
        let (start, from) = (Instant::now(), self.asked());
        while self.asked() < from + more {
            assert!(start.elapsed() < Duration::from_secs(20), "no consulta");
            thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

struct Waiting(Child);

impl Waiting {
    fn finish(self) -> (i32, String) {
        let mut this = std::mem::ManuallyDrop::new(self);
        // SAFETY: `this` no se vuelve a usar ni se suelta.
        finish(unsafe { std::ptr::read(&mut this.0) })
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn finish(child: Child) -> (i32, String) {
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    (out.status.code().unwrap(), text)
}

#[test]
fn wakes_up_with_a_new_answer_and_writes_nothing() {
    let pc = Pc::new("new", 200, answers(1, &[]));
    let waiting = pc.start();
    pc.until_asked(3);
    let before = fs::read_to_string(pc.session()).unwrap();
    pc.says(200, answers(1, &[(7, "A")]));
    assert_eq!(waiting.finish(), (0, "Hay una respuesta nueva. Corra: coord answers\n".into()));
    assert_eq!(fs::read_to_string(pc.session()).unwrap(), before);
    assert!(bodies(&pc.log, ANSWERS).iter().all(|b| b["listening"] == true));
}

#[test]
fn a_shown_answer_does_not_wake_it_but_a_changed_one_does() {
    let pc = Pc::new("changed", 200, answers(1, &[(7, "A")]));
    pc.shown(json!({ "7": "A" }));
    let mut waiting = pc.start();
    pc.until_asked(4);
    // Otra orden aplicó la última: sigue escuchando.
    pc.says(200, answers(0, &[]));
    pc.until_asked(3);
    assert!(waiting.0.try_wait().unwrap().is_none());
    pc.says(200, answers(1, &[(7, "B")]));
    assert!(waiting.finish().1.contains("respuesta nueva"));
    // El agente aplica la vieja: manda la fecha que vio, y el tablero la rechaza con 409.
    pc.run(&["applied", "7", "Queda así: azul"]);
    assert_eq!(bodies(&pc.log, "/api/v1/decisions/7/applied")[0]["answered_at"], "A");
}

#[test]
fn ends_when_there_is_nothing_to_wait_for() {
    let pc = Pc::new("nothing", 200, answers(0, &[]));
    let (code, text) = pc.run(&["wait"]);
    assert!(code == 0 && text.contains("No hay preguntas sin aplicar"), "{text}");
}

fn inbox(pending: u64, list: Value) -> Value {
    let mut body = answers(pending, &[]);
    body["inbox"] = list;
    body
}

#[test]
fn listens_without_questions_and_a_message_wakes_it() {
    let pc = Pc::new("message", 200, inbox(0, json!([])));
    let mut waiting = pc.start();
    pc.until_asked(4);
    assert!(waiting.0.try_wait().unwrap().is_none());
    pc.says(200, inbox(0, json!([{ "id": 3, "kind": "message", "text": "¿Cómo va?" }])));
    assert_eq!(waiting.finish(), (0, "La persona le escribió. Corra: coord answers\n".into()));
    // La espera no lo muestra, así que tampoco lo confirma.
    assert!(bodies(&pc.log, "/api/v1/inbox/seen").is_empty());
    let (code, text) = pc.run(&["answers"]);
    assert!(code == 0 && text.contains("Mensajes de la persona:\n  [3] ¿Cómo va?"), "{text}");
    assert_eq!(bodies(&pc.log, "/api/v1/inbox/seen")[0]["ids"], json!([3]));
}

#[test]
fn after_twelve_hours_without_questions_asks_to_be_left_again() {
    let mut pc = Pc::new("hours-messages", 200, inbox(0, json!([])));
    pc.tick = TICK;
    let (code, text) = pc.run(&["wait"]);
    assert!(code == 75 && text.contains("Vuelva a dejar en segundo plano: coord wait"), "{text}");
}

#[test]
fn say_reads_the_standard_input() {
    use std::io::Write as _;
    let pc = Pc::new("say", 200, answers(0, &[]));
    let mut child = pc.command(&["say", "--to", "3"], std::process::id()).stdin(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all("Listo.\nQueda una parte.\n".as_bytes()).unwrap();
    let (code, text) = finish(child);
    assert!(code == 0 && text.contains("Mensaje enviado"), "{text}");
    let sent = &bodies(&pc.log, "/api/v1/messages")[0];
    assert_eq!((&sent["text"], &sent["reply_to"]), (&json!("Listo.\nQueda una parte."), &json!(3)));
}

#[test]
fn only_one_per_session() {
    let pc = Pc::new("one", 200, answers(1, &[]));
    let mut first = pc.start();
    pc.until_asked(2);
    let (code, text) = pc.run(&["wait"]);
    assert!(code == 0 && text.contains("Ya hay otra espera"), "{text}");
    assert!(first.0.try_wait().unwrap().is_none());
    // Si muere, el sistema suelta el candado.
    drop(first);
    let _second = pc.start();
    pc.until_asked(2);
}

#[test]
fn ends_in_silence_when_the_session_closes() {
    let pc = Pc::new("closed", 200, answers(1, &[]));
    let mut claude = Command::new("node").args(["-e", "setTimeout(()=>{},60000)"]).spawn().unwrap();
    let waiting = Waiting(pc.command(&["wait"], claude.id()).spawn().unwrap());
    pc.until_asked(2);
    claude.kill().unwrap();
    claude.wait().unwrap();
    assert_eq!(waiting.finish(), (0, String::new()));
}

#[test]
fn after_twelve_hours_asks_to_be_left_again() {
    let mut pc = Pc::new("hours", 200, answers(1, &[]));
    pc.tick = TICK;
    let (code, text) = pc.run(&["wait"]);
    assert!(code == 75 && text.contains("Vuelva a dejar en segundo plano: coord wait"), "{text}");
}

#[test]
fn keeps_trying_without_the_board() {
    let pc = Pc::new("down", 500, json!({}));
    let waiting = pc.start();
    pc.until_asked(4);
    pc.says(200, answers(1, &[(7, "A")]));
    assert_eq!(waiting.finish().0, 0);
}

#[test]
fn says_what_is_missing() {
    for (status, body, says) in [
        (401, json!({ "message": "La conexión ya no sirve." }), "coord login"),
        (404, json!({ "message": "Ese puesto no existe." }), "coord start"),
        (409, json!({ "message": "Otra sesión tomó el puesto." }), "coord start"),
        (200, json!({ "answers": [] }), "versión anterior"),
    ] {
        let pc = Pc::new(&format!("missing-{status}"), status, body);
        let (code, text) = pc.run(&["wait"]);
        assert!(code == 1 && text.contains(says), "{status}: {code} {text}");
    }
    // Sin el proceso de la sesión no se sabría cuándo terminar; no llega a decir que escucha.
    let pc = Pc::new("no-process", 200, answers(1, &[]));
    let mut command = pc.command(&["wait"], 0);
    let (code, text) = finish(command.env_remove("CLAUDE_PID").spawn().unwrap());
    assert!(code == 1 && text.contains("solo sirve en Claude Code"), "{text}");
    assert_eq!(pc.asked(), 0);
}

#[test]
fn the_other_commands_ask_for_it_only_when_it_helps() {
    let pc = Pc::new("hint", 200, answers(1, &[]));
    fs::write(pc.dir.join("empty.json"), "{}").unwrap();
    let (report, ask) = (["report", "empty.json"], ["ask", "empty.json"]);
    let start = ["start", "--section", "backend"];
    for args in [&report[..], &ask, &["answers"], &start] {
        let (code, text) = pc.run(args);
        assert!(code == 0 && text.contains(HINT), "{args:?}: {text}");
    }
    // Con una viva, no.
    let waiting = pc.start();
    pc.until_asked(2);
    for args in [&report[..], &["answers"], &start] {
        assert!(!pc.run(args).1.contains(HINT), "{args:?}");
    }
    assert!(pc.run(&ask).1.contains("al momento"));
    drop(waiting);
    // Sin preguntas por aplicar, tampoco.
    pc.says(200, answers(0, &[]));
    for args in [&report[..], &["answers"], &start] {
        assert!(!pc.run(args).1.contains(HINT), "{args:?}");
    }
    // Con mensajes, siempre.
    pc.says(200, inbox(0, json!([])));
    assert!(pc.run(&["answers"]).1.contains(HINT));
    // Ni en otra herramienta.
    pc.says(200, answers(1, &[]));
    let codex = |args: &[&str]| {
        let mut command = pc.command(args, 0);
        command.env_remove("CLAUDECODE").env("AI_AGENT", "codex");
        finish(command.spawn().unwrap())
    };
    assert_eq!(codex(&["start", "--section", "web"]).0, 0);
    for args in [&report[..], &ask, &["answers"]] {
        let (code, text) = codex(args);
        assert!(code == 0 && !text.contains("coord wait"), "{args:?}: {text}");
    }
    assert!(codex(&ask).1.contains("cuando la persona le escriba"));
}
