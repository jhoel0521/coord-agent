use laravel::model::{BelongsTo, model};
use laravel::time::{Timestamp, civil::DateTime};

use crate::coord::fecha;
use crate::models::Station;

#[model]
pub struct Card {
    pub id: i64,
    pub station_id: i64,
    pub key: String,
    /// `doing`, `todo` o `done`.
    pub col: String,
    #[default]
    pub important: bool,
    pub title: String,
    pub summary: Option<String>,
    pub section: Option<String>,
    pub eta: Option<String>,
    #[column("ref")]
    #[serde(rename = "ref")]
    pub referencia: Option<String>,
    #[default]
    pub position: i64,
    #[default]
    pub dropped: bool,
    #[serde(serialize_with = "fecha::ser_opt")]
    pub read_at: Option<DateTime>,
    /// Lo último que hizo el agente con ella, en `events`.
    pub event_id: Option<i64>,
    /// La tarea de la persona de la que salió, en `events`.
    pub task_event_id: Option<i64>,
    /// La asignó la persona y el agente todavía no la tomó.
    #[default]
    pub assigned: bool,
    #[serde(serialize_with = "fecha::ser_marca")]
    pub created_at: Option<Timestamp>,
    #[serde(serialize_with = "fecha::ser_marca")]
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub station: BelongsTo<Station>,
}
