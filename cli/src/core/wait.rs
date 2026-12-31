//! Esperar el turno.

use std::time::Duration;

use super::{Reply, State, is_final};

/// Lo que se deja libre para el sistema al correr sin tablero.
pub const MARGIN_MB: u64 = 3072;
/// Latidos fallidos seguidos con los que se deja de esperar al tablero.
const FAILED_BEATS: u32 = 3;

/// El candado de la PC que hace falta ahora.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Need {
    /// El tablero todavía no dio lugar.
    Nothing,
    Shared,
    /// Sin tablero: una sola prueba a la vez.
    Exclusive,
}

/// Lo que se sabe en esta vuelta.
pub struct Facts {
    /// Si se consiguió el candado que pidió `need`.
    pub locked: bool,
    pub free_mb: u64,
    pub elapsed: Duration,
}

#[derive(PartialEq, Debug)]
pub enum Step {
    Run,
    /// Seguir esperando y, si hay texto, decirlo.
    Keep(Option<String>),
    /// Se venció la espera.
    /// Con el motivo, por si no se alcanzó a decir.
    GiveUp(Option<String>),
}

#[derive(PartialEq, Debug)]
pub enum Heard {
    Nothing,
    Tell(String),
    /// La persona la quitó de la cola.
    Released,
    /// Se sigue sin tablero, con el rechazo si lo hubo.
    GoLocal(Option<(u16, String)>),
}

pub struct Wait {
    ram_mb: u64,
    limit: Duration,
    need: Need,
    failed: u32,
    number: Option<String>,
}

impl Wait {
    /// `number` es el de la reserva; sin él se corre sin tablero.
    pub fn new(ram_mb: u64, limit: Duration, number: Option<&str>) -> Self {
        let need = if number.is_some() { Need::Nothing } else { Need::Exclusive };
        Wait { ram_mb, limit, need, failed: 0, number: number.map(String::from) }
    }

    pub fn need(&self) -> Need {
        self.need
    }

    pub fn step(&self, facts: &Facts) -> Step {
        let mut text = None;
        if self.need != Need::Nothing && !facts.locked {
            text = Some("esperando a que termine otra prueba en esta PC".to_string());
        } else if self.need == Need::Shared {
            return Step::Run;
        } else if self.need == Need::Exclusive {
            let need = self.ram_mb.saturating_add(MARGIN_MB);
            if facts.free_mb >= need {
                return Step::Run;
            }
            // Sin cifras exactas: cambiarían a cada lectura.
            text = Some(format!("esperando RAM libre: hacen falta {need} MB"));
        }
        // Después de lo anterior: aunque el tablero haya tardado, con lugar se corre.
        if facts.elapsed >= self.limit { Step::GiveUp(text) } else { Step::Keep(text) }
    }

    /// Lo que contestó el tablero. Sin tablero ya no se escucha.
    pub fn hear(&mut self, reply: Reply) -> Heard {
        if self.need == Need::Exclusive {
            return Heard::Nothing;
        }
        match reply {
            Reply::State(state) => {
                self.failed = 0;
                match state.status.as_str() {
                    "cancelled" => Heard::Released,
                    "running" => {
                        self.need = Need::Shared;
                        Heard::Nothing
                    }
                    _ => {
                        self.need = Need::Nothing;
                        Heard::Tell(self.queued(&state))
                    }
                }
            }
            Reply::Rejected { status, message } if is_final(status) => {
                self.need = Need::Exclusive;
                Heard::GoLocal(Some((status, message)))
            }
            Reply::Rejected { .. } | Reply::Failed => {
                self.failed += 1;
                // Con el lugar ya dado, solo falta el candado: se sigue latiendo.
                if self.need == Need::Shared || self.failed < FAILED_BEATS {
                    return Heard::Nothing;
                }
                self.need = Need::Exclusive;
                Heard::GoLocal(None)
            }
        }
    }

    fn queued(&self, state: &State) -> String {
        let reason = state.reason.as_deref().unwrap_or("esperando cupo");
        let number = self.number.as_deref().unwrap_or("-");
        match state.position {
            Some(position) => format!("en cola, lugar {position} (número {number}): {reason}"),
            None => format!("en cola (número {number}): {reason}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: Duration = Duration::from_secs(3600);

    fn state(status: &str) -> Reply {
        Reply::State(State { status: status.into(), position: Some(2), ..Default::default() })
    }

    fn step(wait: &Wait, locked: bool, free_mb: u64, elapsed: Duration) -> Step {
        wait.step(&Facts { locked, free_mb, elapsed })
    }

    #[test]
    fn runs_with_the_turn_and_the_lock() {
        let mut wait = Wait::new(100, HOUR, Some("9"));
        assert_eq!(wait.need(), Need::Nothing);
        assert_eq!(step(&wait, false, 0, Duration::ZERO), Step::Keep(None));
        assert_eq!(wait.hear(state("queued")), Heard::Tell("en cola, lugar 2 (número 9): esperando cupo".into()));
        assert_eq!(wait.hear(state("running")), Heard::Nothing);
        assert_eq!(wait.need(), Need::Shared);
        assert!(matches!(step(&wait, false, 0, Duration::ZERO), Step::Keep(Some(_))));
        // Con lugar se corre aunque la espera haya vencido.
        assert_eq!(step(&wait, true, 0, HOUR), Step::Run);
    }

    #[test]
    fn the_wait_has_a_limit() {
        for number in [None, Some("9")] {
            let wait = Wait::new(100, HOUR, number);
            assert!(matches!(step(&wait, false, 0, HOUR), Step::GiveUp(_)));
        }
    }

    #[test]
    fn three_failures_in_a_row_leave_the_board() {
        let mut wait = Wait::new(100, HOUR, Some("9"));
        wait.hear(Reply::Failed);
        wait.hear(Reply::Failed);
        wait.hear(state("queued"));
        assert_eq!(wait.hear(Reply::Failed), Heard::Nothing);
        assert_eq!(wait.hear(Reply::Failed), Heard::Nothing);
        assert_eq!(wait.hear(Reply::Failed), Heard::GoLocal(None));
        assert_eq!(wait.need(), Need::Exclusive);
        assert_eq!(wait.hear(state("cancelled")), Heard::Nothing);
    }

    #[test]
    fn failures_do_not_take_a_given_turn() {
        let mut wait = Wait::new(100, HOUR, Some("9"));
        wait.hear(state("running"));
        for _ in 0..5 {
            assert_eq!(wait.hear(Reply::Failed), Heard::Nothing);
        }
        assert_eq!(wait.need(), Need::Shared);
    }

    #[test]
    fn a_final_rejection_leaves_the_board_at_once() {
        for status in [401, 404, 409] {
            let mut wait = Wait::new(100, HOUR, Some("9"));
            wait.hear(state("running"));
            let reply = Reply::Rejected { status, message: "no".into() };
            assert_eq!(wait.hear(reply), Heard::GoLocal(Some((status, "no".into()))));
        }
        let mut wait = Wait::new(100, HOUR, Some("9"));
        assert_eq!(wait.hear(Reply::Rejected { status: 429, message: "no".into() }), Heard::Nothing);
    }

    #[test]
    fn released_by_the_person() {
        assert_eq!(Wait::new(100, HOUR, Some("9")).hear(state("cancelled")), Heard::Released);
    }

    #[test]
    fn without_board_needs_the_lock_and_free_ram() {
        let wait = Wait::new(100, HOUR, None);
        assert_eq!(wait.need(), Need::Exclusive);
        assert!(matches!(step(&wait, false, 90_000, Duration::ZERO), Step::Keep(Some(_))));
        let Step::Keep(Some(text)) = step(&wait, true, 3171, Duration::ZERO) else { panic!() };
        assert!(text.contains("3172 MB"), "{text}");
        assert_eq!(step(&wait, true, 3172, Duration::ZERO), Step::Run);
    }
}
