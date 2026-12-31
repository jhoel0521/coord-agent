//! Responder y archivar preguntas.
use laravel::db;
use laravel::model::update;
use laravel::prelude::{IntoResponse, Json, Request, Response};
use laravel::routing::Params;
use laravel::time::ToSpan;
use serde_json::json;

use crate::coord::aviso::{abortar_si, aviso};
use crate::coord::events::{self, New};
use crate::coord::{fecha, solo};
use crate::models::{Decision, Station};

#[laravel::input]
#[validate(anyone)]
pub struct Respuesta {
    #[validate(required, max_length(2000))]
    pub answer: String,
}

pub async fn answer(Params(id): Params<i64>, request: Request) -> laravel::Result<Response> {
    let Respuesta { answer }: Respuesta = request.validate().await?;

    db::transaction(async |_| {
        let Some(mut decision) = Decision::find(id).await? else {
            return Err(aviso(409, "La pregunta cambió. Léala otra vez antes de responder."));
        };
        abortar_si(
            decision.applied_at.is_some(),
            409,
            "El agente ya aplicó esta respuesta y no se puede cambiar.",
        )?;

        abortar_si(
            Station::find_or_fail(decision.station_id).await?.archived_at.is_some(),
            409,
            "Ese agente está archivado y ya no recibe respuestas.",
        )?;

        // La misma respuesta repetida conserva su hora, así el agente no la ve como un cambio.
        if decision.answer.as_deref() != Some(answer.as_str()) {
            update!(decision {
                answer: answer.clone(),
                answered_at: fecha::ahora_us()
            })
            .await?;
            let new = New {
                kind: "answer",
                author: "person",
                text: Some(answer.clone()),
                data: Some(json!({ "decision_id": decision.id })),
                reply_to: decision.event_id,
                ..New::default()
            };
            events::add(decision.station_id, new).await?;
        }

        Ok(Json(solo(&decision, &["id", "answer", "answered_at"])).into_response())
    })
    .await
}

pub async fn destroy(Params(id): Params<i64>) -> laravel::Result<Response> {
    let mut decision = Decision::find_or_fail(id).await?;
    abortar_si(
        decision.applied_at.is_none(),
        409,
        "El agente todavía no aplicó esta respuesta.",
    )?;

    // No se borra la fila: si el agente repite la pregunta, no debe volver. Con una fecha vieja sale del tablero.
    update!(decision {
        applied_at: fecha::ahora_us() - 1.year()
    })
    .await?;

    Ok(Json(json!({ "ok": true })).into_response())
}
