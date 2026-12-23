//! Procesos atados a `coord`: si `coord` muere, muere todo lo que lanzó.
//!
//! En Windows hay dos Job Objects con «matar al cerrar»: uno de `coord`, que se hereda a todo lo
//! que lanza, y otro anidado por prueba, para cortarla sin morir con ella. En Linux la prueba va
//! en su propio grupo de procesos.

use std::io;
use std::process::{Child, Command};

use sysinfo::System;

use crate::machine;

#[cfg(windows)]
pub use windows::Tie;

#[cfg(unix)]
pub use unix::Tie;

#[cfg(windows)]
mod windows {
    use std::collections::HashSet;
    use std::os::windows::io::AsRawHandle;

    use win32job::{ExtendedLimitInfo, Job};

    use super::*;

    fn kill_on_close() -> Option<Job> {
        let mut info = ExtendedLimitInfo::new();
        info.limit_kill_on_job_close();
        Job::create_with_limit_info(&info).ok()
    }

    pub struct Tie(Option<&'static Job>);

    pub struct Tree(Option<Job>);

    impl Tie {
        /// Hay que llamarla antes de lanzar la prueba.
        pub fn new() -> Self {
            let job = kill_on_close().filter(|job| job.assign_current_process().is_ok());
            // Nunca se suelta: cerrar el Job mata a `coord` antes de devolver su código.
            Tie(job.map(|job| &*Box::leak(Box::new(job))))
        }

        pub fn spawn(&self, command: &mut Command) -> io::Result<(Child, Tree)> {
            let child = command.spawn()?;
            // Si falla porque ya terminó, no hay nada que atar.
            let job = kill_on_close()
                .filter(|job| job.assign_process(child.as_raw_handle() as isize).is_ok());
            Ok((child, Tree(job)))
        }

        /// RAM de `coord` y de todo lo que lanzó, incluidos los nietos huérfanos.
        pub fn used_mb(&self, system: &mut System, tree: Option<&Tree>) -> u64 {
            let job = self.0.or_else(|| tree.and_then(|t| t.0.as_ref()));
            let own = std::process::id();
            match job.and_then(|job| job.query_process_id_list().ok()) {
                Some(ids) => {
                    let ids: HashSet<u32> = ids.into_iter().map(|id| id as u32).collect();
                    machine::used_mb(system, |_, pid| pid == own || ids.contains(&pid))
                }
                None => machine::used_mb(system, |system, pid| machine::descends(system, pid, own)),
            }
        }
    }

    impl Tree {
        /// Termina la prueba y sus descendientes.
        pub fn kill(&mut self, child: &mut Child) {
            // Al cerrarse el Job mueren todos.
            self.0 = None;
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(unix)]
mod unix {
    use std::os::unix::process::CommandExt;

    use super::*;

    pub struct Tie;

    /// Grupo de procesos de la prueba.
    pub struct Tree(libc::pid_t);

    impl Tie {
        pub fn new() -> Self {
            Tie
        }

        pub fn spawn(&self, command: &mut Command) -> io::Result<(Child, Tree)> {
            let child = command.process_group(0).spawn()?;
            let group = child.id() as libc::pid_t;
            Ok((child, Tree(group)))
        }

        /// RAM de `coord`, sus descendientes y el grupo de la prueba.
        pub fn used_mb(&self, system: &mut System, tree: Option<&Tree>) -> u64 {
            let own = std::process::id();
            machine::used_mb(system, |system, pid| {
                machine::descends(system, pid, own)
                    // SAFETY: getpgid solo consulta.
                    || tree.is_some_and(|t| unsafe { libc::getpgid(pid as libc::pid_t) } == t.0)
            })
        }
    }

    impl Tree {
        /// Termina la prueba y sus descendientes.
        pub fn kill(&mut self, child: &mut Child) {
            let mut system = System::new().expect("No se puede medir esta PC");
            // Los que se cambiaron de grupo se siguen por el padre, antes de matar a nadie.
            let root = child.id();
            let others = machine::pids(&mut system, |system, pid| machine::descends(system, pid, root));
            // SAFETY: solo señales a procesos que lanzó `coord`.
            unsafe {
                libc::killpg(self.0, libc::SIGKILL);
                for pid in others {
                    libc::kill(pid as libc::pid_t, libc::SIGKILL);
                }
            }
            let _ = child.wait();
        }
    }
}
