//! Candado local de la PC. El sistema operativo lo suelta solo si `coord` muere.
//!
//! Con lugar dado por el tablero se toma `run.lock` compartido. Sin tablero, en exclusivo: así
//! espera a todas las que ya corren y las demás la esperan.

use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;

pub struct Lock {
    file: File,
    exclusive: bool,
}

impl Lock {
    pub fn open(dir: &Path, name: &str) -> io::Result<Self> {
        let mut options = OpenOptions::new();
        let file = options.read(true).write(true).create(true).truncate(false).open(dir.join(name))?;
        Ok(Lock { file, exclusive: false })
    }

    pub fn try_shared(&self) -> bool {
        self.file.try_lock_shared().is_ok()
    }

    /// Una vez tomado, lo conserva.
    pub fn try_exclusive(&mut self) -> bool {
        self.exclusive = self.exclusive || self.file.try_lock().is_ok();
        self.exclusive
    }
}
