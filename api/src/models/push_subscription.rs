use laravel::model::model;
use laravel::time::Timestamp;

use crate::coord::fecha;

#[model]
pub struct PushSubscription {
    pub id: i64,
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
    #[serde(serialize_with = "fecha::ser_marca")]
    pub created_at: Option<Timestamp>,
    #[serde(serialize_with = "fecha::ser_marca")]
    pub updated_at: Option<Timestamp>,
}
