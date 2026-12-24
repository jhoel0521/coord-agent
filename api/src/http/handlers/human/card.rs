//! Marcar tarjetas como leídas.
use laravel::db::{self, col, values};
use laravel::http::Json;
use laravel::prelude::{IntoResponse, Request, Response};
use serde_json::json;

use crate::coord::fecha;
use crate::coord::reglas::PhpBool;

#[laravel::input]
#[validate(anyone)]
struct Leidas {
    #[validate(present)]
    ids: Vec<i64>,
    #[validate(required, PhpBool)]
    read: bool,
}

pub async fn read(request: Request) -> laravel::Result<Response> {
    let input: Leidas = request.validate().await?;
    let read_at = input.read.then(fecha::ahora);

    // Sin pasar por el modelo: leer una tarjeta no cambia su `updated_at`.
    // Por partes, porque SQLite admite un número limitado de parámetros.
    db::transaction(async |_| {
        for ids in input.ids.chunks(1000) {
            db::table("cards")
                .filter(col("id").is_in(ids))
                .update(values! { read_at: read_at })
                .await?;
        }
        Ok(())
    })
    .await?;

    Ok(Json(json!({ "ok": true })).into_response())
}
