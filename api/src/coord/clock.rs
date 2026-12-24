//! Horario de reportes: :00 y :30, o solo :00 cuando la persona no está disponible.

use jiff::{SignedDuration, Timestamp, tz::TimeZone};

/// Modo de disponibilidad de la persona.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Sigue la ventana de silencio (`from`–`to`).
    Auto,
    /// De viaje: reporta cada hora, sin importar la ventana.
    Away,
    /// Disponible: reporta cada media hora, sin importar la ventana.
    Available,
}

impl Mode {
    /// Lee el nombre del modo tal como lo guarda la base de datos.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "auto" => Some(Self::Auto),
            "away" => Some(Self::Away),
            "available" => Some(Self::Available),
            _ => None,
        }
    }
}

pub struct Clock {
    pub tz: TimeZone,
    pub mode: Mode,
    /// Inicio y fin de la ventana de silencio, en formato «HH:MM» local.
    pub from: String,
    pub to: String,
}

impl Clock {
    pub fn new(tz: TimeZone, mode: Mode, from: String, to: String) -> Self {
        Self { tz, mode, from, to }
    }

    /// Minutos desde medianoche en la zona horaria del reloj.
    fn minutos_locales(&self, at: Timestamp) -> i64 {
        let local = at.as_second() + i64::from(self.tz.to_offset(at).seconds());
        local.rem_euclid(86_400) / 60
    }

    pub fn quiet(&self, at: Timestamp) -> bool {
        match self.mode {
            Mode::Away => return true,
            Mode::Available => return false,
            Mode::Auto => {}
        }
        let t = self.minutos_locales(at);
        let desde = minutos_de(&self.from);
        let hasta = minutos_de(&self.to);

        if desde <= hasta {
            t >= desde && t < hasta
        } else {
            t >= desde || t < hasta
        }
    }

    pub fn next(&self, now: Timestamp) -> Timestamp {
        let slot = self.floor(now) + SignedDuration::from_mins(30);

        if self.es_media_hora(slot) && self.quiet(slot) {
            slot + SignedDuration::from_mins(30)
        } else {
            slot
        }
    }

    pub fn previous(&self, now: Timestamp) -> Timestamp {
        let slot = self.floor(now);

        if self.es_media_hora(slot) && self.quiet(slot) {
            slot - SignedDuration::from_mins(30)
        } else {
            slot
        }
    }

    /// Un agente en marcha está atrasado si pasó un horario (con 6 minutos de gracia) y no reportó para él.
    pub fn late(&self, reported_at: Option<Timestamp>, status: &str, now: Timestamp) -> bool {
        if matches!(status, "idle" | "done") {
            return false;
        }
        let Some(reported) = reported_at else {
            return false;
        };

        reported < self.previous(now - SignedDuration::from_mins(6)) - SignedDuration::from_mins(2)
    }

    /// Redondea hacia abajo al horario de media hora en la hora local, con segundos en cero.
    fn floor(&self, at: Timestamp) -> Timestamp {
        let off = i64::from(self.tz.to_offset(at).seconds());
        let local = at.as_second() + off;

        Timestamp::from_second(local - local.rem_euclid(1800) - off).expect("un horario dentro del rango de Timestamp")
    }

    fn es_media_hora(&self, at: Timestamp) -> bool {
        self.minutos_locales(at) % 60 == 30
    }
}

/// Convierte «HH:MM» en minutos desde medianoche.
fn minutos_de(hhmm: &str) -> i64 {
    let (h, m) = hhmm.split_once(':').expect("la hora tiene formato HH:MM");
    let h: i64 = h.parse().expect("hora numérica");
    let m: i64 = m.parse().expect("minutos numéricos");

    h * 60 + m
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMA: &str = "America/Lima";

    fn reloj(mode: Mode) -> Clock {
        Clock::new(
            TimeZone::get(LIMA).expect("zona horaria Lima"),
            mode,
            "22:00".to_string(),
            "08:00".to_string(),
        )
    }

    fn con_ventana(mode: Mode, from: &str, to: &str) -> Clock {
        Clock::new(
            TimeZone::get(LIMA).expect("zona horaria Lima"),
            mode,
            from.to_string(),
            to.to_string(),
        )
    }

    /// Instante «HH:MM» del 23 de diciembre de 2026 en Lima.
    fn at(time: &str) -> Timestamp {
        let (h, m) = time.split_once(':').expect("formato HH:MM");
        let (h, m): (i8, i8) = (h.parse().unwrap(), m.parse().unwrap());

        jiff::civil::date(2026, 12, 23)
            .at(h, m, 0, 0)
            .to_zoned_datetime(TimeZone::get(LIMA).unwrap())
            .unwrap()
            .timestamp()
    }

    fn hora_local(c: &Clock, ts: Timestamp) -> String {
        let m = c.minutos_locales(ts);
        format!("{:02}:{:02}", m / 60, m % 60)
    }

    fn next(time: &str, mode: Mode) -> String {
        let c = reloj(mode);
        hora_local(&c, c.next(at(time)))
    }

    #[test]
    fn next_report() {
        let casos = [
            ("14:05", "14:30"),
            ("14:29", "14:30"),
            ("14:30", "15:00"),
            ("21:45", "22:00"),
            ("21:59", "22:00"),
            ("22:00", "23:00"),
            ("22:10", "23:00"),
            ("23:00", "00:00"),
            ("07:20", "08:00"),
            ("07:59", "08:00"),
            ("08:00", "08:30"),
        ];
        for (ahora, esperado) in casos {
            assert_eq!(next(ahora, Mode::Auto), esperado, "desde {ahora}");
        }
    }

    #[test]
    fn travel_mode_is_hourly_and_available_mode_ignores_the_window() {
        assert_eq!(next("10:10", Mode::Away), "11:00");
        assert_eq!(next("11:00", Mode::Away), "12:00");
        assert_eq!(next("22:10", Mode::Available), "22:30");
    }

    #[test]
    fn window_without_midnight_crossing() {
        let c = con_ventana(Mode::Auto, "13:00", "15:00");
        let siguiente = |t: &str| hora_local(&c, c.next(at(t)));
        let anterior = |t: &str| hora_local(&c, c.previous(at(t)));

        assert_eq!(siguiente("12:50"), "13:00");
        assert_eq!(siguiente("13:10"), "14:00");
        assert_eq!(siguiente("14:20"), "15:00");
        assert_eq!(siguiente("14:45"), "15:00");
        assert_eq!(siguiente("15:00"), "15:30");
        assert_eq!(anterior("14:10"), "14:00");
        assert_eq!(anterior("14:40"), "14:00");
        assert_eq!(anterior("15:10"), "15:00");
    }

    #[test]
    fn midnight_crossing() {
        assert_eq!(next("23:45", Mode::Auto), "00:00");
        assert_eq!(next("23:50", Mode::Auto), "00:00");
        assert_eq!(next("23:59", Mode::Auto), "00:00");
        // 00:30 cae dentro de la ventana de silencio: se salta a 01:00.
        assert_eq!(next("00:10", Mode::Auto), "01:00");
        let c = reloj(Mode::Auto);
        assert_eq!(hora_local(&c, c.previous(at("00:40"))), "00:00");
        assert_eq!(hora_local(&c, c.previous(at("23:10"))), "23:00");
    }

    #[test]
    fn exact_slot_instants() {
        let c = reloj(Mode::Auto);
        assert_eq!(c.next(at("14:00")), at("14:30"));
        assert_eq!(c.next(at("14:30")), at("15:00"));
        assert_eq!(c.previous(at("14:30")), at("14:30"));
        assert_eq!(c.previous(at("14:00")), at("14:00"));
        // Un instante justo antes de :30 todavía pertenece al horario de :00.
        let antes = at("14:29") + SignedDuration::from_secs(59) + SignedDuration::from_nanos(999_999_999);
        assert_eq!(c.previous(antes), at("14:00"));
        assert_eq!(c.next(antes), at("14:30"));
    }

    #[test]
    fn late_agents() {
        let clock = reloj(Mode::Auto);
        let late = |reported: &str, now: &str, status: &str| clock.late(Some(at(reported)), status, at(now));

        assert!(late("14:01", "14:36", "working"));
        assert!(!late("14:01", "14:35", "working"));
        // Hasta 2 minutos antes cuenta como el reporte de ese horario; antes de eso no.
        assert!(!late("14:28", "14:36", "working"));
        assert!(late("14:27", "14:36", "working"));
        assert!(late("14:01", "14:36", "blocked"));
        assert!(!late("14:01", "14:36", "done"));
        assert!(!late("14:01", "14:36", "idle"));
        assert!(!clock.late(None, "working", at("14:36")));
    }

    #[test]
    fn mode_parse() {
        assert_eq!(Mode::parse("auto"), Some(Mode::Auto));
        assert_eq!(Mode::parse("away"), Some(Mode::Away));
        assert_eq!(Mode::parse("available"), Some(Mode::Available));
        assert_eq!(Mode::parse("otro"), None);
    }
}
