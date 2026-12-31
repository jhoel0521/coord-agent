//! El espacio libre en disco antes de correr.

const WARN_MB: u64 = 5 * 1024;
const STOP_MB: u64 = 1024;

#[derive(PartialEq, Debug)]
pub enum Space {
    Enough,
    /// Correr, avisando.
    Little(String),
    /// No correr.
    AlmostNone(String),
}

/// Si no se pudo medir, se corre.
pub fn check(free_mb: Option<u64>) -> Space {
    match free_mb {
        Some(free) if free < STOP_MB => Space::AlmostNone(format!(
            "no se corrió: quedan {} libres en este disco. Libere espacio con una orden sin «coord run».",
            super::gb(free)
        )),
        Some(free) if free < WARN_MB => {
            Space::Little(format!("quedan {} libres en este disco", super::gb(free)))
        }
        _ => Space::Enough,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warns_and_then_stops() {
        assert_eq!(check(Some(6 * 1024)), Space::Enough);
        assert_eq!(check(None), Space::Enough);
        assert_eq!(check(Some(4096)), Space::Little("quedan 4,0 GB libres en este disco".into()));
        assert!(matches!(check(Some(512)), Space::AlmostNone(t) if t.contains("quedan 0,5 GB libres")));
    }
}
