use laravel::model::{BelongsTo, model};
use laravel::time::{Timestamp, civil::DateTime};

use crate::coord::fecha;
use crate::models::{Host, Station};

#[model]
pub struct Lease {
    pub id: i64,
    pub host_id: i64,
    pub station_id: i64,
    pub sub: Option<String>,
    pub label: String,
    pub ram_mb: i64,
    #[default]
    pub cpu: i64,
    #[default]
    pub heavy: bool,
    /// `queued`, `running`, `finished`, `killed`, `cancelled`, `expired` o `lost`.
    #[default]
    pub status: String,
    pub reason: Option<String>,
    pub position: Option<i64>,
    pub used_mb: Option<i64>,
    pub peak_mb: Option<i64>,
    pub exit_code: Option<i64>,
    #[default]
    pub low_reads: i64,
    pub ttl_seconds: i64,
    #[serde(serialize_with = "fecha::ser")]
    pub expires_at: DateTime,
    #[serde(serialize_with = "fecha::ser_opt")]
    pub queued_at: Option<DateTime>,
    #[serde(serialize_with = "fecha::ser_opt")]
    pub started_at: Option<DateTime>,
    #[serde(serialize_with = "fecha::ser_opt")]
    pub kill_at: Option<DateTime>,
    #[serde(serialize_with = "fecha::ser_opt")]
    pub ended_at: Option<DateTime>,
    /// La huella del comando; un `coord` anterior no la manda.
    pub command_key: Option<String>,
    #[serde(serialize_with = "fecha::ser_opt")]
    pub advanced_at: Option<DateTime>,
    /// `agent`, `person` o `returned` (la persona la devolvió a la cola).
    pub advanced_by: Option<String>,
    #[serde(serialize_with = "fecha::ser_marca")]
    pub created_at: Option<Timestamp>,
    #[serde(serialize_with = "fecha::ser_marca")]
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub host: BelongsTo<Host>,
    #[belongs_to]
    pub station: BelongsTo<Station>,
}
