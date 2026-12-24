use laravel::model::{BelongsTo, model};
use laravel::time::{Timestamp, civil::DateTime};

use crate::coord::fecha;
use crate::models::Host;

#[model]
pub struct Credential {
    pub id: i64,
    pub host_id: i64,
    pub tool: String,
    pub profile: Option<String>,
    #[serde(skip)]
    pub token_hash: String,
    #[serde(serialize_with = "fecha::ser_opt")]
    pub last_used_at: Option<DateTime>,
    #[serde(serialize_with = "fecha::ser_marca")]
    pub created_at: Option<Timestamp>,
    #[serde(serialize_with = "fecha::ser_marca")]
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub host: BelongsTo<Host>,
}
