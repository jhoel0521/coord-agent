//! El cierre de una prueba interrumpida.

use std::time::Duration;

/// Lo que tiene la prueba para limpiar al interrumpirla.
pub const GRACE: Duration = Duration::from_secs(5);
/// Lo máximo que se insiste en cerrar lo que quede.
pub const CLOSING: Duration = Duration::from_secs(2);
/// Una herramienta que avisa a todos los procesos uno por uno no está insistiendo.
const SAME_NOTICE: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum From {
    /// La terminal, que ya avisó a la prueba.
    Terminal,
    /// Un programa, solo a `coord`.
    Program,
    /// Murió el otro proceso de `coord`.
    OuterDied,
}

/// Los avisos recibidos: el primero pide limpiar y otro más, cerrar ya.
#[derive(Default)]
pub struct Notices {
    first: Option<Duration>,
    insisted: bool,
}

impl Notices {
    pub const fn new() -> Self {
        Notices { first: None, insisted: false }
    }

    /// `now` se cuenta desde cualquier momento fijo. Devuelve si es el primero.
    pub fn note(&mut self, from: From, now: Duration) -> bool {
        let Some(first) = self.first else {
            self.first = Some(now);
            return true;
        };
        let same = from == From::Program && now.saturating_sub(first) < SAME_NOTICE;
        self.insisted |= !same;
        false
    }

    pub fn insisted(&self) -> bool {
        self.insisted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn insisted(notices: &[(From, u64)]) -> bool {
        let mut all = Notices::new();
        for (from, ms) in notices {
            all.note(*from, Duration::from_millis(*ms));
        }
        all.insisted()
    }

    #[test]
    fn a_second_notice_is_insisting() {
        assert!(!insisted(&[(From::Terminal, 0)]));
        assert!(insisted(&[(From::Terminal, 0), (From::Terminal, 300)]));
        assert!(insisted(&[(From::Terminal, 0), (From::OuterDied, 10)]));
        // La herramienta avisó dos veces casi juntas: es el mismo aviso.
        assert!(!insisted(&[(From::Program, 0), (From::Program, 900)]));
        assert!(insisted(&[(From::Program, 0), (From::Program, 1000)]));
    }
}
