use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::{Timestamp, civil::DateTime};

use crate::coord::fecha;
use crate::models::{Card, Decision, Host, Lease};

#[model]
pub struct Station {
    pub id: i64,
    pub host_id: i64,
    pub root: String,
    pub section: String,
    pub project: String,
    pub goal: String,
    pub tool: String,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub profile: Option<String>,
    pub branch: Option<String>,
    pub session: String,
    #[default]
    pub status: String,
    pub note: Option<String>,
    #[default]
    pub done: i64,
    #[default]
    pub total: i64,
    #[serde(serialize_with = "fecha::ser_opt")]
    pub reported_at: Option<DateTime>,
    #[serde(serialize_with = "fecha::ser_opt")]
    pub seen_at: Option<DateTime>,
    #[serde(serialize_with = "fecha::ser_opt")]
    pub archived_at: Option<DateTime>,
    /// Hasta qué hecho leyó la persona.
    pub read_event_id: Option<i64>,
    pub last_event_id: Option<i64>,
    #[serde(serialize_with = "fecha::ser_marca")]
    pub created_at: Option<Timestamp>,
    #[serde(serialize_with = "fecha::ser_marca")]
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub host: BelongsTo<Host>,
    #[has_many]
    pub cards: HasMany<Card>,
    #[has_many]
    pub decisions: HasMany<Decision>,
    #[has_many]
    pub leases: HasMany<Lease>,
}
