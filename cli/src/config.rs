//! Archivos de `~/.coord` (o `COORD_HOME`).

use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::identity::Who;
use crate::os;

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Config {
    /// Dirección del tablero, sin barra final.
    pub url: Option<String>,
    /// Vacío hasta el primer login.
    pub machine_id: String,
    /// Credencial de cada herramienta.
    pub credentials: BTreeMap<String, String>,
}

impl Config {
    /// La única herramienta conectada, sin contar el monitor, que no es un agente.
    pub fn only_tool(&self) -> Option<&str> {
        let mut tools = self.credentials.keys().filter(|t| *t != crate::monitor::TOOL);
        tools.next().filter(|_| tools.next().is_none()).map(String::as_str)
    }

    /// Crea el identificador de esta PC una sola vez; después hay que guardar.
    pub fn ensure_machine_id(&mut self) -> Result<&str> {
        if self.machine_id.is_empty() {
            let mut bytes = [0u8; 16];
            getrandom::fill(&mut bytes).context("No se pudo generar el identificador de esta PC")?;
            self.machine_id = bytes.iter().map(|b| format!("{b:02x}")).collect();
        }
        Ok(&self.machine_id)
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Session {
    pub who: Who,
    pub tool: String,
    #[serde(default)]
    pub pid: Option<u32>,
    /// Inicio del proceso, por si el número se reutiliza: la hora en segundos o, en Linux,
    /// lo que llevaba encendida la PC.
    #[serde(default)]
    pub pid_started_at: Option<u64>,
    /// Respuestas mostradas: id de la decisión y su `answered_at`.
    #[serde(default)]
    pub answers: BTreeMap<String, String>,
    /// Lo que se mandó en `start`, para repetirlo si la sesión se reinicia.
    #[serde(default)]
    pub project: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
}

pub fn dir() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("COORD_HOME").filter(|d| !d.is_empty()) {
        return Ok(dir.into());
    }
    let home = std::env::home_dir().context("No se encontró su carpeta personal; defina COORD_HOME")?;
    Ok(home.join(".coord"))
}

/// La carpeta de `coord`, creada si faltaba: para el candado.
pub fn ensure_dir() -> Result<PathBuf> {
    let dir = dir()?;
    private_dir(&dir)?;
    Ok(dir)
}

/// Sin archivo devuelve la configuración vacía.
pub fn load() -> Result<Config> {
    load_in(&dir()?)
}

pub fn save(config: &Config) -> Result<()> {
    save_in(&dir()?, config)
}

pub fn load_session(id: &str) -> Result<Option<Session>> {
    load_session_in(&dir()?, id)
}

pub fn save_session(id: &str, session: &Session) -> Result<()> {
    save_session_in(&dir()?, id, session)
}

/// Todas las sesiones guardadas, cada una con el nombre de su archivo.
pub fn sessions() -> Result<Vec<(String, Session)>> {
    sessions_in(&dir()?)
}

pub fn load_in(dir: &Path) -> Result<Config> {
    Ok(read(&dir.join("config.json"))?.unwrap_or_default())
}

pub fn save_in(dir: &Path, config: &Config) -> Result<()> {
    write(dir, "config.json", config)
}

pub fn load_session_in(dir: &Path, id: &str) -> Result<Option<Session>> {
    read(&dir.join("sessions").join(file_name(id)?))
}

pub fn save_session_in(dir: &Path, id: &str, session: &Session) -> Result<()> {
    private_dir(dir)?;
    write(&dir.join("sessions"), &file_name(id)?, session)
}

pub fn delete_session_in(dir: &Path, id: &str) -> Result<()> {
    let _ = fs::remove_file(dir.join("sessions").join(wait_file(id)?));
    match fs::remove_file(dir.join("sessions").join(file_name(id)?)) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            Err(e).context("No se pudo borrar una sesión anterior")
        }
        _ => Ok(()),
    }
}

/// El candado de `coord wait` de una sesión, junto a ella.
pub fn wait_file(id: &str) -> Result<String> {
    Ok(file_name(id)?.replace(".json", ".wait"))
}

/// Omite los archivos dañados: uno malo no debe frenar a las demás sesiones.
pub fn sessions_in(dir: &Path) -> Result<Vec<(String, Session)>> {
    let entries = match fs::read_dir(dir.join("sessions")) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e).context("No se pudieron leer las sesiones guardadas"),
    };
    let mut all = Vec::new();
    for entry in entries {
        let path = entry?.path();
        let Some(id) = path.file_name().and_then(|n| n.to_str()?.strip_suffix(".json")) else {
            continue;
        };
        if let Ok(Some(session)) = read(&path) {
            all.push((id.to_string(), session));
        }
    }
    Ok(all)
}

/// El identificador viene de la herramienta: no puede salirse de la carpeta.
fn file_name(id: &str) -> Result<String> {
    anyhow::ensure!(!id.is_empty(), "La sesión no tiene identificador");
    let safe: String = id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    Ok(format!("{safe}.json"))
}

fn read<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("No se pudo leer {}", path.display())),
    };
    serde_json::from_slice(&bytes).map(Some).with_context(|| {
        format!("El archivo {} está dañado; revíselo o bórrelo", path.display())
    })
}

/// Escribe aparte y renombra, para que otro agente nunca lea un archivo a medias.
pub fn write<T: Serialize>(dir: &Path, name: &str, value: &T) -> Result<()> {
    private_dir(dir)?;
    let temp = dir.join(format!("{name}.{}.tmp", std::process::id()));
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    os::private_file(&mut options);
    let mut file = options
        .open(&temp)
        .with_context(|| format!("No se pudo escribir en {}", dir.display()))?;
    file.write_all(&serde_json::to_vec_pretty(value)?)?;
    drop(file);
    // En Windows el reemplazo puede fallar un instante si otro agente está leyendo.
    let target = dir.join(name);
    for _ in 0..20 {
        if fs::rename(&temp, &target).is_ok() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    fs::rename(&temp, &target).with_context(|| format!("No se pudo guardar {name}"))
}

fn private_dir(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir).with_context(|| format!("No se pudo crear {}", dir.display()))?;
    Ok(os::private_dir(dir)?)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Carpeta temporal vacía, propia de cada prueba.
    pub(crate) fn temp_home(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("coord-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn session(section: &str) -> Session {
        Session {
            who: Who { root: "demo-app".into(), section: section.into(), session: "s-1".into() },
            tool: "claude-code".into(),
            pid: Some(10),
            pid_started_at: Some(20),
            answers: BTreeMap::from([("3".into(), "2026-01-01T00:00:00Z".into())]),
            project: Some("demo-app".into()),
            model: None,
        }
    }

    #[test]
    fn saves_and_reads_back() {
        let home = temp_home("config");
        assert_eq!(load_in(&home).unwrap(), Config::default());
        let mut config = Config { url: Some("https://tablero.example".into()), ..Default::default() };
        let id = config.ensure_machine_id().unwrap().to_string();
        assert_eq!(id.len(), 32);
        assert_eq!(config.ensure_machine_id().unwrap(), id);
        config.credentials.insert("codex".into(), "t".into());
        save_in(&home, &config).unwrap();
        save_in(&home, &config).unwrap();
        assert_eq!(load_in(&home).unwrap(), config);

        assert!(sessions_in(&home).unwrap().is_empty());
        save_session_in(&home, "s-1", &session("backend")).unwrap();
        assert_eq!(load_session_in(&home, "s-1").unwrap(), Some(session("backend")));
        assert_eq!(load_session_in(&home, "otra").unwrap(), None);
        assert_eq!(sessions_in(&home).unwrap(), [("s-1".to_string(), session("backend"))]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: PathBuf| fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(home.clone()), 0o700);
            assert_eq!(mode(home.join("config.json")), 0o600);
            assert_eq!(mode(home.join("sessions/s-1.json")), 0o600);
        }
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn damaged_config_is_an_error_and_is_kept() {
        let home = temp_home("damaged");
        fs::create_dir_all(&home).unwrap();
        fs::write(home.join("config.json"), "{mal").unwrap();
        assert!(load_in(&home).is_err());
        assert_eq!(fs::read_to_string(home.join("config.json")).unwrap(), "{mal");
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn session_id_cannot_leave_the_folder() {
        assert_eq!(file_name("../../x").unwrap(), "______x.json");
        assert!(file_name("").is_err());
    }
}
