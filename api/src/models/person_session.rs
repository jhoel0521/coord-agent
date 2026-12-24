use laravel::model::model;
use laravel::time::civil::DateTime;

use crate::coord::fecha;

#[model]
pub struct PersonSession {
    #[key]
    pub id_hash: String,
    #[serde(serialize_with = "fecha::ser")]
    pub last_used_at: DateTime,
}
