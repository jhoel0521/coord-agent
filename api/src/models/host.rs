use laravel::db::Json;
use laravel::model::{HasMany, model};
use laravel::time::{Timestamp, civil::DateTime};
use serde::Serialize;

use crate::coord::fecha;
use crate::models::{Credential, Lease, Station, ser_numero};

/// Una línea de la lista del monitor: los procesos de un mismo programa, sumados.
#[laravel::input]
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Programa {
    #[validate(required, max_length(120), not_regex(r"[/\\]"))]
    pub name: String,
    #[validate(required, one_of(["tests", "agents", "system", "apps"]))]
    pub group: String,
    #[validate(required, between(1, 100000))]
    pub count: i64,
    #[validate(required, between(0, 100000000))]
    pub ram_mb: i64,
    #[validate(required, between(0.0, 100.0))]
    pub cpu_pct: f64,
}

#[model]
pub struct Host {
    pub id: i64,
    pub machine_id: String,
    pub name: String,
    pub os: Option<String>,
    pub ram_total_mb: Option<i64>,
    pub ram_free_mb: Option<i64>,
    pub cpu_threads: Option<i64>,
    #[serde(serialize_with = "ser_numero")]
    pub cpu_pct: Option<f64>,
    #[serde(serialize_with = "ser_numero")]
    pub temp_c: Option<f64>,
    #[default]
    pub margin_mb: i64,
    #[default]
    pub max_temp: i64,
    #[serde(serialize_with = "fecha::ser_opt")]
    pub seen_at: Option<DateTime>,
    pub tasks: Option<Json<Vec<Programa>>>,
    /// La hora de todo lo que manda el monitor.
    #[serde(serialize_with = "fecha::ser_opt")]
    pub tasks_at: Option<DateTime>,
    pub disk_free_mb: Option<i64>,
    #[serde(serialize_with = "ser_numero")]
    pub disk_busy_pct: Option<f64>,
    /// Ya no se usa, pero tiene chats archivados.
    #[serde(serialize_with = "fecha::ser_opt")]
    pub hidden_at: Option<DateTime>,
    #[serde(serialize_with = "fecha::ser_marca")]
    pub created_at: Option<Timestamp>,
    #[serde(serialize_with = "fecha::ser_marca")]
    pub updated_at: Option<Timestamp>,

    #[has_many]
    pub credentials: HasMany<Credential>,
    #[has_many]
    pub stations: HasMany<Station>,
    #[has_many]
    pub leases: HasMany<Lease>,
}
