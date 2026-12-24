//! Liberar una reserva.
use laravel::db;
use laravel::prelude::{IntoResponse, Json, Response};
use laravel::routing::Params;
use serde_json::json;

use crate::coord::leases;
use crate::models::{Host, Lease};

pub async fn destroy(Params(id): Params<i64>) -> laravel::Result<Response> {
    db::transaction(async |_| {
        let lease = Lease::find_or_fail(id).await?;
        leases::cancel(Lease::id.eq(id), "La persona la liberó desde el tablero").await?;
        leases::advance(&Host::find_or_fail(lease.host_id).await?).await
    })
    .await?;

    Ok(Json(json!({ "ok": true })).into_response())
}
