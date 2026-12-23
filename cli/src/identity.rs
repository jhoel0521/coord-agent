//! Quién es esta sesión.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::config;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Who {
    /// Carpeta principal del proyecto.
    pub root: String,
    pub section: String,
    pub session: String,
}

type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

const NOT_STARTED: &str = "Esta sesión todavía no tiene puesto. Corra: coord start --section <sección> --goal \"<objetivo>\"";

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// Herramienta que corre `coord`, si el entorno lo dice.
pub fn tool() -> Option<String> {
    tool_from(&env)
}

fn tool_from(env: Env) -> Option<String> {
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

/// La carpeta que contiene el `git-common-dir`; sin git, la misma. Siempre con `/`.
pub fn main_root(cwd: &Path) -> String {
    let git = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
        .output();
    let root = git
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .and_then(|text| Some(Path::new(text.trim()).parent()?.to_path_buf()))
        .unwrap_or_else(|| cwd.to_path_buf());
    root.to_string_lossy().replace('\\', "/")
}

/// El puesto que guardó `coord start` para esta sesión.
pub fn current() -> Result<Who> {
    let cwd = std::env::current_dir().context("No se pudo leer la carpeta actual")?;
    current_from(&config::dir()?, &env, &cwd)
}

fn current_from(home: &Path, env: Env, cwd: &Path) -> Result<Who> {
    let tool = tool_from(env);
    if tool.as_deref() == Some("claude-code") {
        let id = env("CLAUDE_CODE_SESSION_ID").context("Claude Code no indicó su sesión")?;
        return Ok(config::load_session_in(home, &id)?.context(NOT_STARTED)?.who);
    }
    // Las demás herramientas no dan sesión: se busca por carpeta.
    let root = main_root(cwd);
    let mut found = config::sessions_in(home)?
        .into_iter()
        .map(|(_, s)| s)
        .filter(|s| s.who.root == root && tool.as_ref().is_none_or(|t| *t == s.tool));
    let Some(first) = found.next() else {
        bail!(NOT_STARTED)
    };
    if found.next().is_some() {
        bail!("Hay varios puestos en esta carpeta y no se sabe cuál es el suyo");
    }
    Ok(first.who)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Session;
    use crate::config::tests::temp_home;

    fn vars<'a>(list: &'a [(&str, &str)]) -> impl Fn(&str) -> Option<String> + 'a {
        |name| list.iter().find(|(k, _)| *k == name).map(|(_, v)| v.to_string())
    }

    #[test]
    fn detects_tool() {
        let tool = |list: &[(&str, &str)]| tool_from(&vars(list));
        assert_eq!(tool(&[("AI_AGENT", "claude-code_2-0_agent")]).unwrap(), "claude-code");
        assert_eq!(tool(&[("CLAUDECODE", "1")]).unwrap(), "claude-code");
        assert_eq!(tool(&[("AI_AGENT", "codex-cli")]).unwrap(), "codex");
        assert_eq!(tool(&[("AI_AGENT", "otra_1.0")]).unwrap(), "otra");
        assert_eq!(tool(&[("CLAUDECODE", "0")]), None);
    }

    fn save(home: &Path, id: &str, tool: &str, root: &str, section: &str) {
        let session = Session {
            who: Who { root: root.into(), section: section.into(), session: id.into() },
            tool: tool.into(),
            pid: None,
            pid_started_at: None,
            answers: Default::default(),
        };
        config::save_session_in(home, id, &session).unwrap();
    }

    #[test]
    fn claude_reads_its_own_session() {
        let home = temp_home("claude");
        let env = [("CLAUDECODE", "1"), ("CLAUDE_CODE_SESSION_ID", "abc")];
        let env = vars(&env);
        let error = current_from(&home, &env, Path::new(".")).unwrap_err();
        assert!(error.to_string().contains("coord start"));
        save(&home, "otra", "claude-code", "demo-app", "web");
        assert!(current_from(&home, &env, Path::new(".")).is_err());
        save(&home, "abc", "claude-code", "demo-app", "backend");
        let who = current_from(&home, &env, Path::new(".")).unwrap();
        assert_eq!((who.section.as_str(), who.session.as_str()), ("backend", "abc"));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn other_tools_match_by_folder() {
        let home = temp_home("codex");
        let cwd = temp_home("codex-cwd");
        std::fs::create_dir_all(&cwd).unwrap();
        let root = main_root(&cwd);
        let env = [("AI_AGENT", "codex")];
        let env = vars(&env);
        save(&home, "a", "gemini", &root, "web");
        save(&home, "b", "codex", "otra-carpeta", "web");
        assert!(current_from(&home, &env, &cwd).is_err());
        save(&home, "c", "codex", &root, "backend");
        assert_eq!(current_from(&home, &env, &cwd).unwrap().session, "c");
        save(&home, "d", "codex", &root, "web");
        assert!(current_from(&home, &env, &cwd).is_err());
        std::fs::remove_dir_all(home).unwrap();
        std::fs::remove_dir_all(cwd).unwrap();
    }
}
