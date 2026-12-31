use laravel::db::Json;
use laravel::model::{BelongsTo, model};
use laravel::time::{Timestamp, civil::DateTime};
use serde::{Deserialize, Serialize};

use crate::coord::fecha;
use crate::models::Station;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Opcion {
    pub label: String,
    pub detail: Option<String>,
    pub recommended: bool,
}

/// Todo lo que se escriba aquí va con `fecha::ahora_us()`: dos respuestas seguidas deben tener un
/// `answered_at` distinto.
#[model]
pub struct Decision {
    pub id: i64,
    pub station_id: i64,
    pub key: String,
    pub question: String,
    pub context: Option<String>,
    pub example: Option<String>,
    pub options: Json<Vec<Opcion>>,
    #[default]
    pub urgent: bool,
    #[default]
    pub multiple: bool,
    pub answer: Option<String>,
    #[serde(serialize_with = "fecha::ser_opt")]
    pub answered_at: Option<DateTime>,
    pub result: Option<String>,
    #[serde(serialize_with = "fecha::ser_opt")]
    pub applied_at: Option<DateTime>,
    /// La pregunta, en `events`.
    pub event_id: Option<i64>,
    #[serde(serialize_with = "fecha::ser_marca_us")]
    pub created_at: Option<Timestamp>,
    #[serde(serialize_with = "fecha::ser_marca_us")]
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub station: BelongsTo<Station>,
}
