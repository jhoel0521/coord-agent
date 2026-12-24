//! Los ajustes de la persona (tabla `settings`, valores en JSON) y el reloj que sale de ellos.
use laravel::db::{self, col, values};
use serde_json::Value;

use crate::config::coord::Coord;
use crate::coord::clock::{Clock, Mode};
use crate::models::Setting;

pub struct Settings {
    /// `auto`, `away` o `available`.
    pub mode: String,
    pub quiet_from: String,
    pub quiet_to: String,
    pub digest_due: bool,
    /// Los proyectos que pasan primero en la cola, en orden.
    pub project_order: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: "auto".into(),
            quiet_from: "22:00".into(),
            quiet_to: "08:00".into(),
            digest_due: false,
            project_order: Vec::new(),
        }
    }
}

/// Lo guardado sobre los valores por defecto.
pub async fn all() -> laravel::Result<Settings> {
    let mut settings = Settings::default();
    for row in Setting::query().get().await? {
        let Ok(value) = serde_json::from_str::<Value>(&row.value) else {
            continue;
        };
        match (row.key.as_str(), value) {
            ("mode", Value::String(v)) => settings.mode = v,
            ("quiet_from", Value::String(v)) => settings.quiet_from = v,
            ("quiet_to", Value::String(v)) => settings.quiet_to = v,
            ("digest_due", Value::Bool(v)) => settings.digest_due = v,
            ("project_order", Value::Array(v)) => {
                settings.project_order = v.iter().filter_map(Value::as_str).map(str::to_owned).collect();
            }
            _ => {}
        }
    }

    Ok(settings)
}

/// Guarda (upsert) un valor como JSON.
pub async fn put(key: &str, value: Value) -> laravel::Result<()> {
    db::table("settings")
        .upsert(
            [values! { key: key.to_owned(), value: value.to_string() }],
            ["key"],
            ["value"],
        )
        .await?;

    Ok(())
}

/// Baja la marca del resumen pendiente; `true` solo para quien la encontró levantada.
pub async fn take_digest_due() -> laravel::Result<bool> {
    // Un solo UPDATE: dos pedidos a la vez no pueden mandar el mismo resumen.
    let updated = db::table("settings")
        .filter(col("key").eq("digest_due"))
        .filter(col("value").eq("true"))
        .update(values! { value: "false" })
        .await?;

    Ok(updated > 0)
}

/// El `Clock::current()` de PHP.
pub async fn reloj() -> laravel::Result<Clock> {
    let settings = all().await?;
    let mode = match settings.mode.as_str() {
        "auto" => Mode::Auto,
        "away" => Mode::Away,
        _ => Mode::Available,
    };
    let tz = laravel::config().section::<Coord>().tz();

    Ok(Clock::new(tz, mode, settings.quiet_from, settings.quiet_to))
}
