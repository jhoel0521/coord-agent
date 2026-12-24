use laravel::model::{HasMany, model};
use laravel::time::{Timestamp, civil::DateTime};

use crate::coord::fecha;
use crate::models::{Credential, Lease, Station, ser_numero};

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
