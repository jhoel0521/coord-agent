//! Liberar una reserva, adelantarla o devolverla a la cola.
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

/// La pone primera en la cola.
pub async fn advance(Params(id): Params<i64>) -> laravel::Result<Response> {
    let body = db::transaction(async |_| leases::go_next(Lease::find_or_fail(id).await?, "person").await).await?;

    Ok(Json(body).into_response())
}

/// La devuelve al lugar que le toca.
pub async fn give_back(Params(id): Params<i64>) -> laravel::Result<Response> {
    let body = db::transaction(async |_| leases::give_back(Lease::find_or_fail(id).await?).await).await?;

    Ok(Json(body).into_response())
}
