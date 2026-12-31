//! Marcar tarjetas como leídas.
use laravel::db::{self, FromRow, col, values};
use laravel::http::Json;
use laravel::prelude::{IntoResponse, Request, Response};
use serde_json::json;

use crate::coord::events::{self, New};
use crate::coord::reglas::PhpBool;
use crate::coord::{fecha, stations};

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

    #[derive(FromRow)]
    struct Fila {
        id: i64,
        station_id: i64,
        title: String,
        event_id: Option<i64>,
    }

    // Sin pasar por el modelo: leer una tarjeta no cambia su `updated_at`.
    // Por partes, porque SQLite admite un número limitado de parámetros. Solo las que cambian: repetirlo
    // no agrega nada al historial.
    db::transaction(async |_| {
        for ids in input.ids.chunks(1000) {
            let filas: Vec<Fila> = db::table("cards")
                .select(["id", "station_id", "title", "event_id"])
                .filter(col("id").is_in(ids))
                .filter(col("station_id").is_in(stations::active_ids()))
                .filter(if input.read {
                    col("read_at").is_null()
                } else {
                    col("read_at").is_not_null()
                })
                .order_by("id")
                .get()
                .await?;
            db::table("cards")
                .filter(col("id").is_in(filas.iter().map(|fila| fila.id).collect::<Vec<_>>()))
                .update(values! { read_at: read_at })
                .await?;
            for fila in filas {
                let new = New {
                    kind: if input.read { "card_read" } else { "card_unread" },
                    author: "person",
                    title: Some(fila.title),
                    reply_to: fila.event_id,
                    ..New::default()
                };
                events::add(fila.station_id, new).await?;
            }
        }
        Ok(())
    })
    .await?;

    Ok(Json(json!({ "ok": true })).into_response())
}
