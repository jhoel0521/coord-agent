//! Cuándo manda datos el monitor.

/// Recibe las horas en milisegundos del reloj de la PC, que sigue contando con la PC suspendida.
pub struct Pace {
    every: u64,
    last: Option<u64>,
    failed: bool,
    live: bool,
}

impl Pace {
    pub fn new(every: u64) -> Self {
        Pace { every, last: None, failed: false, live: false }
    }

    /// ¿El próximo pedido lleva datos o solo pregunta si alguien mira?
    pub fn due(&self, now: u64) -> bool {
        self.live
            || self.failed
            // Si el reloj volvió atrás no se sabe cuánto pasó.
            || self.last.is_none_or(|last| now < last || now - last >= self.every)
    }

    pub fn succeeded(&mut self, sent: bool, now: u64, live: bool) {
        if sent {
            self.last = Some(now);
            self.failed = false;
        }
        self.live = live;
    }

    pub fn failed(&mut self) {
        self.failed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERY: u64 = 300_000;

    #[test]
    fn at_the_start_and_every_five_minutes() {
        let mut pace = Pace::new(EVERY);
        assert!(pace.due(1_000_000));
        pace.succeeded(true, 1_000_000, false);
        assert!(!pace.due(1_005_000) && !pace.due(1_299_999));
        pace.succeeded(false, 1_005_000, false);
        assert!(pace.due(1_300_000), "preguntar no cuenta como informar");
        // La PC estuvo suspendida, o el reloj volvió atrás.
        assert!(pace.due(90_000_000) && pace.due(999_999));
    }

    #[test]
    fn always_while_someone_looks() {
        let mut pace = Pace::new(EVERY);
        pace.succeeded(true, 1000, true);
        assert!(pace.due(6000));
        pace.succeeded(true, 6000, false);
        assert!(!pace.due(11_000));
    }

    #[test]
    fn at_once_when_the_network_returns() {
        let mut pace = Pace::new(EVERY);
        pace.succeeded(true, 1000, false);
        pace.failed();
        assert!(pace.due(6000));
        pace.succeeded(true, 6000, false);
        assert!(!pace.due(11_000));
    }
}
