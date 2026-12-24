use laravel::model::model;
use laravel::time::{Timestamp, civil::DateTime};

use crate::coord::fecha;

#[model]
pub struct LoginRequest {
    pub id: i64,
    #[serde(skip)]
    pub device_code_hash: String,
    pub user_code: String,
    pub machine_id: String,
    pub host_name: String,
    pub os: String,
    pub tool: String,
    pub profile: Option<String>,
    /// `pending`, `approved`, `rejected` o `delivered`.
    #[default]
    pub status: String,
    #[serde(serialize_with = "fecha::ser")]
    pub expires_at: DateTime,
    #[serde(serialize_with = "fecha::ser_marca")]
    pub created_at: Option<Timestamp>,
    #[serde(serialize_with = "fecha::ser_marca")]
    pub updated_at: Option<Timestamp>,
}
