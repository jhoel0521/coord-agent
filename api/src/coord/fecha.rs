//! Fechas. La base guarda `2026-12-23 18:00:00` (UTC, sin zona) y SQLite la compara como texto:
//! por eso lo que se filtra u ordena es `DateTime` y sale siempre de este módulo.
//! `created_at`/`updated_at` son `Timestamp` y los escribe el framework: solo se muestran.

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::Offset;
use serde::{Serialize, Serializer};

/// La hora actual, sin fracción de segundo, como guarda PHP todo salvo `decisions`.
/// Respeta el reloj de las pruebas.
pub fn ahora() -> DateTime {
    let ahora = actual();

    ahora
        .with()
        .subsec_nanosecond(0)
        .build()
        .expect("la hora actual es válida")
}

/// La hora actual con microsegundos, para todo lo que se escribe en `decisions`.
pub fn ahora_us() -> DateTime {
    let ahora = actual();
    let mut us = ahora.subsec_nanosecond() / 1_000;
    // El framework recorta los ceros finales y PHP escribe siempre seis cifras.
    if us % 1_000 == 0 {
        us += 1;
    }

    ahora
        .with()
        .subsec_nanosecond(us * 1_000)
        .build()
        .expect("la hora actual es válida")
}

fn actual() -> DateTime {
    desde(laravel::now().timestamp())
}

pub fn desde(instante: Timestamp) -> DateTime {
    Offset::UTC.to_datetime(instante)
}

/// Para lo que trabaja con instantes, como el reloj de reportes.
pub fn instante(fecha: DateTime) -> Timestamp {
    Offset::UTC
        .to_timestamp(fecha)
        .expect("una fecha guardada cabe en un instante")
}

/// Una fecha que llega de fuera: con `Z` o desfase se pasa a UTC; sin zona ya es UTC.
pub fn leer(texto: &str) -> Option<DateTime> {
    texto
        .parse::<Timestamp>()
        .map(desde)
        .ok()
        .or_else(|| texto.parse().ok())
}

/// El texto que PHP pone en el JSON: `2026-12-23T18:00:00.000000Z`.
pub fn json(fecha: DateTime) -> String {
    format!(
        "{}.{:06}Z",
        fecha.strftime("%Y-%m-%dT%H:%M:%S"),
        fecha.subsec_nanosecond() / 1_000
    )
}

pub fn json_opt(fecha: Option<DateTime>) -> Option<String> {
    fecha.map(json)
}

pub fn ser<S: Serializer>(fecha: &DateTime, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&json(*fecha))
}

pub fn ser_opt<S: Serializer>(fecha: &Option<DateTime>, s: S) -> Result<S::Ok, S::Error> {
    json_opt(*fecha).serialize(s)
}

/// `created_at`/`updated_at` de todo salvo `decisions`: PHP los guarda sin fracción.
pub fn ser_marca<S: Serializer>(marca: &Option<Timestamp>, s: S) -> Result<S::Ok, S::Error> {
    json_opt(marca.map(|m| desde(m).with().subsec_nanosecond(0).build().expect("fecha válida"))).serialize(s)
}

/// `created_at`/`updated_at` de `decisions`, con microsegundos.
pub fn ser_marca_us<S: Serializer>(marca: &Option<Timestamp>, s: S) -> Result<S::Ok, S::Error> {
    json_opt(marca.map(desde)).serialize(s)
}
