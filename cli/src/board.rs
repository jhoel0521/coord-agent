//! Puesto, reportes y decisiones. Grupo 6.

use std::path::Path;

use crate::StartArgs;

fn pending() -> i32 {
    eprintln!("Este comando todavía no está listo.");
    1
}

pub fn start(_args: StartArgs) -> i32 {
    pending()
}

pub fn report(_file: Option<&Path>) -> i32 {
    pending()
}

pub fn ask(_file: Option<&Path>) -> i32 {
    pending()
}

pub fn answers() -> i32 {
    pending()
}

pub fn applied(_id: &str, _result: &str) -> i32 {
    pending()
}

pub fn status() -> i32 {
    pending()
}
