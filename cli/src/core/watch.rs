//! La prueba en marcha: cuándo se avisa y cuándo se corta.

use std::time::Duration;

use super::{Reply, is_final};

/// Con menos RAM libre que esto, la PC está por colgarse.
pub const LOW_MB: u64 = 1024;
/// Minutos entre un aviso de avance y el siguiente.
pub const NOTICE_MIN: u64 = 5;
/// Desde este minuto se pide partir la prueba.
const SPLIT_MIN: u64 = 30;

#[derive(PartialEq, Debug)]
pub enum Heard {
    Nothing,
    /// La persona liberó la reserva; la prueba sigue sin ella.
    Released,
    /// El tablero ya no la reconoce; la prueba sigue sin ella.
    Lost(u16, String),
    Cut,
}

pub struct Watch {
    reserved_mb: u64,
    registered: bool,
    used_mb: u64,
    peak_mb: u64,
    /// Medidas seguidas con poca RAM libre.
    low: u32,
    /// Medida en la que se vio que, casi sin RAM, el tablero no decide.
    alone: Option<u32>,
    waiting: Option<u64>,
    notices: u64,
}

impl Watch {
    pub fn new(reserved_mb: u64, registered: bool) -> Self {
        Watch {
            reserved_mb,
            registered,
            used_mb: 0,
            peak_mb: 0,
            low: 0,
            alone: None,
            waiting: None,
            notices: 0,
        }
    }

    pub fn used_mb(&self) -> u64 {
        self.used_mb
    }

    pub fn peak_mb(&self) -> u64 {
        self.peak_mb
    }

    pub fn measured(&mut self, free_mb: u64, used_mb: u64) {
        self.used_mb = used_mb;
        self.peak_mb = self.peak_mb.max(used_mb);
        self.low = if free_mb < LOW_MB { self.low + 1 } else { 0 };
        if self.low == 0 {
            self.alone = None;
        } else if !self.registered {
            self.decide_alone();
        }
    }

    fn decide_alone(&mut self) {
        if self.low >= 2 {
            self.alone.get_or_insert(self.low);
        }
    }

    pub fn hear(&mut self, reply: Reply) -> Heard {
        if !self.registered {
            return Heard::Nothing;
        }
        // Un dato viejo no se repite.
        self.waiting = None;
        match reply {
            Reply::State(state) if state.kill => Heard::Cut,
            Reply::State(state) if state.status == "cancelled" => {
                self.registered = false;
                Heard::Released
            }
            Reply::State(state) => {
                self.waiting = state.waiting;
                self.alone = None;
                Heard::Nothing
            }
            Reply::Rejected { status, message } if is_final(status) => {
                self.registered = false;
                Heard::Lost(status, message)
            }
            Reply::Rejected { .. } | Reply::Failed => {
                self.decide_alone();
                Heard::Nothing
            }
        }
    }

    /// Si el tablero no decide, decide `coord`: ya si se pasó de lo reservado, y si no,
    /// dos medidas después (10 segundos).
    pub fn must_cut(&self) -> bool {
        self.alone.is_some_and(|at| self.used_mb > self.reserved_mb || self.low >= at + 2)
    }

    /// El aviso de avance que toca, si toca. Se cuenta por tiempo cumplido: si la PC se suspendió,
    /// sale uno solo.
    pub fn notice(&mut self, elapsed: Duration, every: Duration) -> Option<String> {
        let due = (elapsed.as_millis() / every.as_millis().max(1)) as u64;
        (due > self.notices).then(|| {
            self.notices = due;
            progress(due, self.waiting)
        })
    }
}

/// El aviso número `notice` de una prueba en marcha. Sin dato del tablero no se dice cuántas esperan.
fn progress(notice: u64, waiting: Option<u64>) -> String {
    let minutes = notice * NOTICE_MIN;
    let mut text = format!("la prueba lleva {minutes} min");
    match waiting {
        Some(0) => text += "; no espera ninguna otra",
        Some(1) => text += "; espera 1 más",
        Some(n) => text += &format!("; esperan {n} más"),
        None => {}
    }
    if minutes >= SPLIT_MIN {
        text += ". Pártala: termine esta parte, suelte el turno y siga con el resto en otra";
    }
    text
}

#[cfg(test)]
mod tests {
    use super::super::State;
    use super::*;

    fn running(waiting: Option<u64>) -> Reply {
        Reply::State(State { status: "running".into(), waiting, ..Default::default() })
    }

    #[test]
    fn progress_text() {
        assert_eq!(progress(1, None), "la prueba lleva 5 min");
        assert_eq!(progress(1, Some(0)), "la prueba lleva 5 min; no espera ninguna otra");
        assert_eq!(progress(5, Some(1)), "la prueba lleva 25 min; espera 1 más");
        let split = "Pártala: termine esta parte, suelte el turno y siga con el resto en otra";
        assert_eq!(progress(6, Some(2)), format!("la prueba lleva 30 min; esperan 2 más. {split}"));
        assert_eq!(progress(7, None), format!("la prueba lleva 35 min. {split}"));
    }

    #[test]
    fn tells_every_five_minutes_and_once_after_a_pause() {
        let every = Duration::from_secs(300);
        let mut watch = Watch::new(100, true);
        watch.hear(running(Some(1)));
        assert_eq!(watch.notice(Duration::from_secs(299), every), None);
        assert!(watch.notice(Duration::from_secs(300), every).unwrap().contains("espera 1 más"));
        assert_eq!(watch.notice(Duration::from_secs(301), every), None);
        watch.hear(Reply::Failed);
        assert_eq!(watch.notice(Duration::from_secs(1300), every).unwrap(), "la prueba lleva 20 min");
        assert_eq!(watch.notice(Duration::from_secs(1301), every), None);
    }

    #[test]
    fn the_board_cuts() {
        let mut watch = Watch::new(100, true);
        assert_eq!(watch.hear(Reply::State(State { kill: true, ..Default::default() })), Heard::Cut);
    }

    #[test]
    fn without_board_it_cuts_alone() {
        // Pasada de lo reservado: a la segunda medida.
        let mut over = Watch::new(100, false);
        over.measured(500, 200);
        assert!(!over.must_cut());
        over.measured(500, 200);
        assert!(over.must_cut());
        // Dentro de lo reservado: dos medidas más.
        let mut within = Watch::new(100, false);
        for cut in [false, false, false, true] {
            within.measured(500, 50);
            assert_eq!(within.must_cut(), cut);
        }
        // Si la RAM vuelve, se empieza de cero.
        within.measured(5000, 50);
        within.measured(500, 50);
        assert!(!within.must_cut());
    }

    #[test]
    fn a_good_reply_cancels_the_cut() {
        let mut watch = Watch::new(1000, true);
        for _ in 0..3 {
            watch.measured(500, 50);
            watch.hear(Reply::Failed);
        }
        watch.hear(running(None));
        watch.measured(500, 50);
        assert!(!watch.must_cut());
        // Mientras el tablero contesta, decide él, aunque se haya pasado de lo reservado.
        watch.measured(500, 5000);
        assert!(!watch.must_cut());
        assert_eq!((watch.used_mb(), watch.peak_mb()), (5000, 5000));
    }

    #[test]
    fn released_or_rejected_keeps_running_alone() {
        let mut watch = Watch::new(100, true);
        let released = Reply::State(State { status: "cancelled".into(), ..Default::default() });
        assert_eq!(watch.hear(released.clone()), Heard::Released);
        assert_eq!(watch.hear(released), Heard::Nothing);
        let mut watch = Watch::new(100, true);
        let rejected = Reply::Rejected { status: 404, message: "no".into() };
        assert_eq!(watch.hear(rejected), Heard::Lost(404, "no".into()));
        let busy = Reply::Rejected { status: 429, message: "despacio".into() };
        assert_eq!(Watch::new(100, true).hear(busy), Heard::Nothing);
    }
}
