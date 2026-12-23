//! Candado local de la PC. El sistema operativo lo suelta solo si `coord` muere.
//!
//! Toda prueba toma `run.lock` compartido y la pesada, además, `heavy.lock`. Sin servidor se toma
//! `run.lock` en exclusivo, así espera a todas las que ya corren.

use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;

pub struct Lock {
    run: File,
    heavy: File,
    exclusive: bool,
}

impl Lock {
    pub fn open(dir: &Path) -> io::Result<Self> {
        let open = |name: &str| {
            OpenOptions::new().read(true).write(true).create(true).truncate(false).open(dir.join(name))
        };
        Ok(Lock { run: open("run.lock")?, heavy: open("heavy.lock")?, exclusive: false })
    }

    /// Para una prueba con cupo: o toma todo lo que necesita o no toma nada.
    pub fn try_shared(&self, heavy: bool) -> bool {
        if self.run.try_lock_shared().is_err() {
            return false;
        }
        if heavy && self.heavy.try_lock().is_err() {
            let _ = self.run.unlock();
            return false;
        }
        true
    }

    /// Para una prueba sin servidor. Una vez tomado, lo conserva.
    pub fn try_exclusive(&mut self) -> bool {
        self.exclusive = self.exclusive || self.run.try_lock().is_ok();
        self.exclusive
    }
}
