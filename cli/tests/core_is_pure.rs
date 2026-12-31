//! `core/` solo recibe datos. Es una ayuda: busca nombres, no entiende el código.

use std::fs;
use std::path::Path;

const FORBIDDEN: [&str; 23] = [
    "target_os", "cfg(unix)", "cfg(windows)", "std::process", "std::fs", "std::net", "std::env",
    "std::thread", "std::io", "std::{", "libc", "sysinfo", "ureq", "Instant", "SystemTime",
    "crate::os", "crate::http", "crate::machine", "crate::config", "crate::board", "crate::lock",
    "crate::identity", "crate::{",
];

fn problems(name: &str, text: &str) -> Vec<String> {
    let found = FORBIDDEN.iter().filter(|word| text.contains(**word));
    found.map(|word| format!("{name}: {word}")).collect()
}

#[test]
fn the_rules_call_nothing_outside() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/core");
    let files: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    assert!(files.len() >= 4, "{files:?}");
    let all: Vec<String> = files
        .iter()
        .flat_map(|f| problems(&f.to_string_lossy(), &fs::read_to_string(f).unwrap()))
        .collect();
    assert!(all.is_empty(), "{all:?}");
}

#[test]
fn it_notices_forbidden_calls() {
    assert_eq!(problems("x", "std::fs::read(a); #[cfg(target_os = \"linux\")]").len(), 2);
    assert!(problems("x", "use std::time::Duration;").is_empty());
}
