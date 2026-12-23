//! La skill viaja dentro del programa, así las dos tienen la misma versión.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};

pub const SKILL: &str = include_str!("../../skill/coord-agent/SKILL.md");

pub fn install() -> i32 {
    let result = std::env::home_dir()
        .context("No se encontró su carpeta personal")
        .and_then(|home| install_in(&home));
    match result {
        Ok(files) => {
            for file in files {
                println!("Skill copiada en {}", file.display());
            }
            0
        }
        Err(error) => {
            eprintln!("{error:#}");
            1
        }
    }
}

/// A `.claude`, a cada `.claude-*` y a `.agents` que existan; sin ninguna, a `.claude`.
fn install_in(home: &Path) -> Result<Vec<PathBuf>> {
    let mut folders: Vec<PathBuf> = fs::read_dir(home)
        .with_context(|| format!("No se pudo leer {}", home.display()))?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            path.is_dir() && (name == ".claude" || name.starts_with(".claude-") || name == ".agents")
        })
        .collect();
    if folders.is_empty() {
        folders.push(home.join(".claude"));
    }
    folders.sort();
    folders
        .into_iter()
        .map(|folder| {
            let dir = folder.join("skills").join("coord-agent");
            let file = dir.join("SKILL.md");
            fs::create_dir_all(&dir)
                .and_then(|_| fs::write(&file, SKILL))
                .with_context(|| format!("No se pudo escribir {}", file.display()))?;
            Ok(file)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::tests::temp_home;

    #[test]
    fn copies_to_every_agent_folder() {
        let home = temp_home("skill");
        for dir in [".claude-trabajo", ".agents", ".otra"] {
            fs::create_dir_all(home.join(dir)).unwrap();
        }
        fs::write(home.join(".claude-nota.json"), "{}").unwrap();
        let files = install_in(&home).unwrap();
        assert_eq!(files.len(), 2);
        for file in files {
            assert_eq!(fs::read_to_string(file).unwrap(), SKILL);
        }
        assert!(!home.join(".claude").exists() && !home.join(".otra/skills").exists());

        fs::create_dir_all(home.join(".claude")).unwrap();
        assert_eq!(install_in(&home).unwrap().len(), 3);
        fs::remove_dir_all(&home).unwrap();

        fs::create_dir_all(&home).unwrap();
        assert!(install_in(&home).unwrap()[0].starts_with(home.join(".claude")));
        fs::remove_dir_all(home).unwrap();
    }
}
