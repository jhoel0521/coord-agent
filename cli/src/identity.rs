//! Quién es esta sesión.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{config, http, machine, os};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Who {
    /// Carpeta principal del proyecto.
    pub root: String,
    pub section: String,
    pub session: String,
}

const NOT_STARTED: &str = "Esta sesión todavía no tiene puesto. Corra: coord start --section <sección> --goal \"<objetivo>\"";

/// Lee una variable de entorno.
type Env = Box<dyn Fn(&str) -> Option<String>>;

/// De dónde salen los datos de la sesión; las pruebas ponen los suyos.
pub(crate) struct Context {
    /// La carpeta `.coord`.
    pub home: PathBuf,
    pub cwd: PathBuf,
    pub env: Env,
    /// Hora de inicio de un proceso; `None` si ya no existe.
    pub start_time: Box<dyn Fn(u32) -> Option<u64>>,
}

impl Context {
    pub fn real() -> Result<Self> {
        Ok(Self {
            home: config::dir()?,
            cwd: std::env::current_dir().context("No se pudo leer la carpeta actual")?,
            env: Box::new(env),
            start_time: Box::new(os::process_start_time),
        })
    }

    pub fn var(&self, name: &str) -> Option<String> {
        (self.env)(name)
    }

    /// La herramienta del entorno o, si no lo dice, la única conectada.
    pub fn tool(&self) -> Option<String> {
        tool_from(&*self.env)
            .or_else(|| config::load_in(&self.home).ok()?.only_tool().map(String::from))
    }

    /// Proceso de la sesión y su hora de inicio. Solo Claude Code lo dice.
    pub fn process(&self) -> Option<(u32, u64)> {
        if self.tool().as_deref() != Some("claude-code") {
            return None;
        }
        let pid = self.var("CLAUDE_PID")?.parse().ok()?;
        Some((pid, (self.start_time)(pid)?))
    }

    /// En Claude Code, el nombre de la carpeta de configuración sin el punto.
    pub fn profile(&self) -> Option<String> {
        if self.tool().as_deref() != Some("claude-code") {
            return None;
        }
        let dir = self.var("CLAUDE_CONFIG_DIR")?;
        let name = dir.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next()?;
        let name = name.trim_start_matches('.');
        (!name.is_empty()).then(|| name.to_string())
    }

    /// Pedido con la credencial de esta herramienta; los 4xx llegan como `Ok`.
    pub fn call(&self, path: &str, json: Option<&Value>) -> Result<(u16, Value), http::Failure> {
        http::authorized(&self.home, self.tool().as_deref(), path, json)
    }

    /// El puesto de esta sesión; si la herramienta la reinició, adopta la anterior.
    pub fn current(&self) -> Result<Who> {
        let tool = self.tool();
        if tool.as_deref() == Some("claude-code") {
            let id = self
                .var("CLAUDE_CODE_SESSION_ID")
                .context("Claude Code no indicó su sesión")?;
            return match config::load_session_in(&self.home, &id)? {
                Some(mut session) => {
                    // Retomada en otro proceso: sin anotarlo, parecería cerrada.
                    if let Some((pid, started)) = self.process()
                        && (session.pid, session.pid_started_at) != (Some(pid), Some(started))
                    {
                        (session.pid, session.pid_started_at) = (Some(pid), Some(started));
                        config::save_session_in(&self.home, &id, &session)?;
                    }
                    Ok(session.who)
                }
                None => self.adopt(&id),
            };
        }
        // Las demás herramientas no dan sesión: se busca por carpeta.
        let root = main_root(&self.cwd);
        let mut found = config::sessions_in(&self.home)?
            .into_iter()
            .map(|(_, s)| s)
            .filter(|s| s.who.root == root && tool.as_ref().is_none_or(|t| *t == s.tool));
        let first = found.next().context(NOT_STARTED)?;
        anyhow::ensure!(
            found.next().is_none(),
            "Hay varios puestos en esta carpeta y no se sabe cuál es el suyo"
        );
        Ok(first.who)
    }

    /// La sesión anterior del mismo proceso y carpeta pasa a ser esta.
    fn adopt(&self, id: &str) -> Result<Who> {
        let (pid, started) = self.process().context(NOT_STARTED)?;
        let root = main_root(&self.cwd);
        let (old_id, mut session) = config::sessions_in(&self.home)?
            .into_iter()
            .find(|(_, s)| {
                s.tool == "claude-code"
                    && s.pid == Some(pid)
                    && s.pid_started_at == Some(started)
                    && s.who.root == root
            })
            .context(NOT_STARTED)?;
        session.who.session = id.to_string();

        let project = session.project.clone().unwrap_or_else(|| project_name(&root));
        let mut request = json!({
            "who": session.who,
            "project": project,
            "take": true,
            "host": machine::sample().host,
        });
        for (key, value) in [
            ("model", session.model.clone()),
            ("provider", self.provider()),
            ("profile", self.profile()),
            ("branch", branch(&self.cwd)),
        ] {
            if let Some(value) = value {
                request[key] = value.into();
            }
        }
        // Si no se pudo avisar, no se guarda nada y el comando siguiente lo repite.
        self.call("/api/v1/start", Some(&request))
            .and_then(http::accepted)
            .context("La sesión se reinició y no se pudo recuperar su puesto")?;
        config::save_session_in(&self.home, id, &session)?;
        config::delete_session_in(&self.home, &old_id)?;
        Ok(session.who)
    }

    pub fn provider(&self) -> Option<String> {
        if self.tool().as_deref() != Some("claude-code") {
            return None;
        }
        let used = |name| self.var(name).is_some_and(|v| v != "0");
        let provider = if used("CLAUDE_CODE_USE_BEDROCK") {
            "bedrock"
        } else if used("CLAUDE_CODE_USE_VERTEX") {
            "vertex"
        } else {
            "anthropic"
        };
        Some(provider.into())
    }
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// Herramienta que corre `coord`, si el entorno lo dice.
pub fn tool() -> Option<String> {
    tool_from(&env)
}

fn tool_from(env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let agent = env("AI_AGENT").unwrap_or_default().to_ascii_lowercase();
    if agent.starts_with("claude-code") || env("CLAUDECODE").as_deref() == Some("1") {
        return Some("claude-code".into());
    }
    let known = ["codex", "opencode", "gemini"];
    if let Some(name) = known.into_iter().find(|k| agent.starts_with(k)) {
        return Some(name.into());
    }
    let prefix = agent.split(['_', '/', ' ']).next().unwrap_or_default();
    (!prefix.is_empty()).then(|| prefix.to_string())
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !text.is_empty()).then_some(text)
}

/// La carpeta que contiene el `git-common-dir`; sin git, la misma. Siempre con `/`.
pub fn main_root(cwd: &Path) -> String {
    let common = git(cwd, &["rev-parse", "--path-format=absolute", "--git-common-dir"]);
    let root = common.and_then(|common| {
        // El git de un submódulo vive dentro del proyecto de afuera: cuenta su propia carpeta.
        if common.contains("/.git/modules/") {
            git(cwd, &["rev-parse", "--show-toplevel"]).map(PathBuf::from)
        } else {
            Path::new(&common).parent().map(Path::to_path_buf)
        }
    });
    normalize(&root.unwrap_or_else(|| cwd.to_path_buf()))
}

/// Una sola forma de escribir cada carpeta: `/`, unidad en mayúscula y los nombres como están en disco.
fn normalize(path: &Path) -> String {
    let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let text = real.to_string_lossy().replace('\\', "/");
    let text = match text.strip_prefix("//?/UNC/") {
        Some(share) => format!("//{share}"),
        None => text.strip_prefix("//?/").unwrap_or(&text).to_string(),
    };
    match text.split_once(':') {
        Some((drive, rest)) if drive.len() == 1 => format!("{}:{rest}", drive.to_ascii_uppercase()),
        _ => text,
    }
}

/// La huella de un comando y de la carpeta donde corre, para reconocerlo la próxima vez. La carpeta
/// se cuenta desde la raíz del *worktree*: así es la misma en todos.
pub fn command_key(command: &[std::ffi::OsString]) -> Option<String> {
    Some(command_key_in(&std::env::current_dir().ok()?, command))
}

fn command_key_in(cwd: &Path, command: &[std::ffi::OsString]) -> String {
    use sha2::{Digest, Sha256};
    let here = normalize(cwd);
    let root = git(cwd, &["rev-parse", "--show-toplevel"]).map(|root| normalize(Path::new(&root)));
    let inside = root.as_deref().and_then(|root| here.strip_prefix(root)).unwrap_or_default();
    let mut hash = Sha256::new();
    hash.update(inside.trim_matches('/'));
    for arg in command {
        hash.update([0]);
        hash.update(arg.to_string_lossy().as_bytes());
    }
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// El nombre del remoto `origin` o, sin él, el de la carpeta.
pub(crate) fn project_name(root: &str) -> String {
    let last = |text: &str| {
        let text = text.trim_end_matches(['/', '\\']);
        let name = text.rsplit(['/', '\\', ':']).next().unwrap_or_default();
        let name = name.strip_suffix(".git").unwrap_or(name);
        (!name.is_empty()).then(|| name.to_string())
    };
    git(Path::new(root), &["remote", "get-url", "origin"])
        .and_then(|url| last(&url))
        .or_else(|| last(root))
        .unwrap_or_else(|| "proyecto".into())
}

/// Rama de la carpeta actual, que en un worktree es la suya.
pub(crate) fn branch(cwd: &Path) -> Option<String> {
    git(cwd, &["symbolic-ref", "--short", "-q", "HEAD"])
}

/// El puesto que guardó `coord start` para esta sesión.
pub fn current() -> Result<Who> {
    Context::real()?.current()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::config::Session;
    use crate::config::tests::temp_home;

    #[cfg(target_os = "linux")]
    #[test]
    fn start_time_does_not_depend_on_the_clock() {
        // Desde el arranque, en centésimas: nunca más que lo que lleva encendida la PC.
        let uptime = std::fs::read_to_string("/proc/uptime").unwrap();
        let uptime: f64 = uptime.split(' ').next().unwrap().parse().unwrap();
        let started = os::process_start_time(std::process::id()).unwrap() as f64 / 100.0;
        assert!(started <= uptime + 1.0 && uptime - started < 300.0, "{started} y {uptime}");
        assert_eq!(os::process_start_time(u32::MAX), None);
    }

    /// Contexto de prueba: el proceso 100 empezó en el instante 5 y no hay otros.
    pub(crate) fn context(name: &str, vars: &[(&str, &str)]) -> Context {
        let home = temp_home(name);
        let cwd = temp_home(&format!("{name}-cwd"));
        std::fs::create_dir_all(&cwd).unwrap();
        let vars: Vec<(String, String)> =
            vars.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        Context {
            home,
            cwd,
            env: Box::new(move |name| {
                vars.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone())
            }),
            start_time: Box::new(|pid| (pid == 100).then_some(5)),
        }
    }

    pub(crate) fn session(id: &str, tool: &str, root: &str, section: &str) -> Session {
        Session {
            who: Who { root: root.into(), section: section.into(), session: id.into() },
            tool: tool.into(),
            pid: None,
            pid_started_at: None,
            answers: Default::default(),
            project: None,
            model: None,
        }
    }

    pub(crate) fn connect(ctx: &Context, url: &str, tool: &str) {
        let mut config = config::load_in(&ctx.home).unwrap();
        config.url = Some(url.into());
        config.credentials.insert(tool.into(), "secreto".into());
        config::save_in(&ctx.home, &config).unwrap();
    }

    fn save(ctx: &Context, session: Session) {
        config::save_session_in(&ctx.home, &session.who.session.clone(), &session).unwrap();
    }

    pub(crate) fn clean(ctx: Context) {
        let _ = std::fs::remove_dir_all(ctx.home);
        let _ = std::fs::remove_dir_all(ctx.cwd);
    }

    pub(crate) const CLAUDE: [(&str, &str); 3] =
        [("CLAUDECODE", "1"), ("CLAUDE_CODE_SESSION_ID", "abc"), ("CLAUDE_PID", "100")];

    #[test]
    fn detects_tool() {
        let tool = |list: &[(&str, &str)]| {
            let ctx = context("detect", list);
            let tool = ctx.tool();
            clean(ctx);
            tool
        };
        assert_eq!(tool(&[("AI_AGENT", "claude-code_2-0_agent")]).unwrap(), "claude-code");
        assert_eq!(tool(&[("CLAUDECODE", "1")]).unwrap(), "claude-code");
        assert_eq!(tool(&[("AI_AGENT", "codex-cli")]).unwrap(), "codex");
        assert_eq!(tool(&[("AI_AGENT", "otra_1.0")]).unwrap(), "otra");
        assert_eq!(tool(&[("CLAUDECODE", "0")]), None);
    }

    #[test]
    fn without_hints_the_only_credential_wins() {
        let ctx = context("only", &[]);
        connect(&ctx, "https://tablero.example", "codex");
        assert_eq!(ctx.tool().as_deref(), Some("codex"));
        // Activar el monitor no cambia nada para quien ya estaba conectado.
        connect(&ctx, "https://tablero.example", "monitor");
        assert_eq!(ctx.tool().as_deref(), Some("codex"));
        assert!(http::credential_in(&ctx.home, None).is_ok());
        connect(&ctx, "https://tablero.example", "gemini");
        assert_eq!(ctx.tool(), None);
        clean(ctx);
    }

    #[test]
    fn profile_is_the_config_folder() {
        for dir in ["x/.claude-trabajo", r"x\.claude-trabajo\"] {
            let ctx = context("profile", &[("CLAUDECODE", "1"), ("CLAUDE_CONFIG_DIR", dir)]);
            assert_eq!(ctx.profile().as_deref(), Some("claude-trabajo"), "{dir}");
            clean(ctx);
        }
    }

    #[test]
    fn claude_reads_its_own_session() {
        let ctx = context("claude", &CLAUDE);
        let error = ctx.current().unwrap_err();
        assert!(error.to_string().contains("coord start"));
        save(&ctx, session("otra", "claude-code", "demo-app", "web"));
        assert!(ctx.current().is_err());
        save(&ctx, session("abc", "claude-code", "demo-app", "backend"));
        let who = ctx.current().unwrap();
        assert_eq!((who.section.as_str(), who.session.as_str()), ("backend", "abc"));
        clean(ctx);
    }

    #[test]
    fn resumed_session_records_its_new_process() {
        let ctx = context("resumed", &CLAUDE);
        let mut old = session("abc", "claude-code", "demo-app", "backend");
        (old.pid, old.pid_started_at) = (Some(300), Some(1));
        save(&ctx, old);
        ctx.current().unwrap();
        let saved = config::load_session_in(&ctx.home, "abc").unwrap().unwrap();
        assert_eq!((saved.pid, saved.pid_started_at), (Some(100), Some(5)));
        clean(ctx);
    }

    #[test]
    fn restarted_session_is_adopted() {
        let ctx = context("adopt", &CLAUDE);
        let (url, server) = http::tests::fake(&[(200, "{}")]);
        connect(&ctx, &url, "claude-code");
        let mut old = session("vieja", "claude-code", &main_root(&ctx.cwd), "backend");
        (old.pid, old.pid_started_at) = (Some(100), Some(5));
        old.project = Some("demo-app".into());
        old.answers.insert("3".into(), "2026-01-01T00:00:00Z".into());
        save(&ctx, old);

        assert_eq!(ctx.current().unwrap().session, "abc");
        let request = server.join().unwrap().remove(0);
        assert!(request.starts_with("post /api/v1/start "), "{request}");
        let body: Value = serde_json::from_str(&request[request.find('{').unwrap()..]).unwrap();
        assert_eq!(body["take"], true);
        assert_eq!(body["who"]["session"], "abc");
        assert_eq!(body["project"], "demo-app");
        let saved = config::sessions_in(&ctx.home).unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!((saved[0].0.as_str(), saved[0].1.answers.len()), ("abc", 1));
        clean(ctx);
    }

    #[test]
    fn another_process_or_folder_is_not_adopted() {
        let ctx = context("noadopt", &CLAUDE);
        let root = main_root(&ctx.cwd);
        for (id, pid, started, root) in [
            ("a", 101, 5, root.as_str()),
            ("b", 100, 4, root.as_str()),
            ("c", 100, 5, "otra-carpeta"),
        ] {
            let mut old = session(id, "claude-code", root, "backend");
            (old.pid, old.pid_started_at) = (Some(pid), Some(started));
            save(&ctx, old);
        }
        assert!(ctx.current().unwrap_err().to_string().contains("coord start"));
        clean(ctx);
    }

    #[test]
    fn other_tools_match_by_folder() {
        let ctx = context("codex", &[("AI_AGENT", "codex")]);
        let root = main_root(&ctx.cwd);
        save(&ctx, session("a", "gemini", &root, "web"));
        save(&ctx, session("b", "codex", "otra-carpeta", "web"));
        assert!(ctx.current().is_err());
        save(&ctx, session("c", "codex", &root, "backend"));
        assert_eq!(ctx.current().unwrap().session, "c");
        save(&ctx, session("d", "codex", &root, "web"));
        assert!(ctx.current().is_err());
        clean(ctx);
    }

    fn run_git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=p", "-c", "user.email=p@tablero.example", "-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(status.status.success(), "{args:?}");
    }

    #[test]
    fn worktrees_share_the_root_and_copies_do_not() {
        let base = temp_home("git");
        let one = base.join("Copia");
        std::fs::create_dir_all(&one).unwrap();
        run_git(&one, &["init", "-q", "-b", "principal"]);
        run_git(&one, &["commit", "-q", "--allow-empty", "-m", "a"]);
        run_git(&one, &["worktree", "add", "-q", "../rama", "-b", "rama"]);
        run_git(&base, &["clone", "-q", "Copia", "dos"]);
        let (tree, two) = (base.join("rama"), base.join("dos"));
        std::fs::create_dir_all(one.join("sub")).unwrap();

        let key = |dir: &Path, args: &[&str]| {
            command_key_in(dir, &args.iter().map(Into::into).collect::<Vec<_>>())
        };
        std::fs::create_dir_all(tree.join("sub")).unwrap();
        let test = key(&one, &["pnpm", "test"]);
        assert_eq!((test.len(), &test), (64, &key(&tree, &["pnpm", "test"])));
        assert_eq!(key(&one.join("sub"), &["x"]), key(&tree.join("sub"), &["x"]));
        assert_ne!(key(&one.join("sub"), &["x"]), key(&one, &["x"]));
        assert_ne!(test, key(&one, &["pnpm", "tes", "t"]));
        assert_ne!(test, key(&one, &["pnpmtest"]));
        // Sin git, solo cuenta el comando. Es la huella de siempre: cambiarla borraría la historia.
        assert_eq!(
            key(&base, &["pnpm", "test"]),
            "41eb08a950915c56f7f6dc86dfa38f82d33b5f873e963dd9fd08950068441530"
        );

        let root = main_root(&one);
        assert!(root.ends_with("/Copia") && !root.contains('\\'), "{root}");
        assert_eq!(main_root(&one.join("sub")), root);
        assert_eq!(main_root(&tree), root);
        assert_ne!(main_root(&two), root);
        assert_eq!(branch(&tree).as_deref(), Some("rama"));
        assert_eq!(project_name(&root), "Copia");
        assert_eq!(project_name(&main_root(&two)), "Copia");
        run_git(&two, &["remote", "set-url", "origin", "git@tablero.example:equipo/demo-app.git"]);
        assert_eq!(project_name(&main_root(&two)), "demo-app");
        #[cfg(windows)]
        {
            let text = one.to_string_lossy().replace('/', "\\");
            let odd = format!("{}{}", text[..1].to_lowercase(), text[1..].to_uppercase());
            assert_eq!(main_root(Path::new(&odd)), root);
        }
        let _ = std::fs::remove_dir_all(base);
    }
}
