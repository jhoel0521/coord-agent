//! Lo que un agente recibe de la persona y le contesta en el chat.
use axum::Extension;
use laravel::container::Inject;
use laravel::db;
use laravel::prelude::{IntoResponse, Json, Request, Response, StatusCode};
use laravel::routing::Params;
use serde_json::json;

use crate::coord::aviso::{abortar_si, aviso};
use crate::coord::events::{self, New};
use crate::coord::notifier;
use crate::coord::stations::{self, Who};
use crate::http::middleware::agent::Agent;
use crate::http::middleware::limit::Intentos;
use crate::models::Card;

/// Mensajes que un puesto puede escribir por hora.
const PER_HOUR: u32 = 60;

#[laravel::input]
#[validate(anyone)]
struct Vistos {
    who: Who,
    #[validate(present, max_items(50))]
    ids: Vec<i64>,
}

#[laravel::input]
#[validate(anyone)]
struct Mensaje {
    who: Who,
    #[validate(required, max_length(4000))]
    text: String,
    reply_to: Option<i64>,
    #[validate(required, max_length(64))]
    client_id: String,
}

#[laravel::input]
#[validate(anyone)]
struct Rechazo {
    who: Who,
    #[validate(required, max_length(2000))]
    reason: String,
}

/// `coord` ya le mostró estos mensajes al agente.
pub async fn seen(Extension(agent): Extension<Agent>, mut request: Request) -> laravel::Result<Response> {
    request.transform_input(stations::complete_who);
    let Vistos { who, ids } = request.validate().await?;
    db::transaction(async |_| {
        let station = stations::find(&agent.credential, &who).await?;
        events::seen(station.id, &ids).await
    })
    .await?;

    Ok(Json(json!({ "ok": true })).into_response())
}

pub async fn store(
    Extension(agent): Extension<Agent>,
    intentos: Inject<Intentos>,
    mut request: Request,
) -> laravel::Result<Response> {
    request.transform_input(stations::complete_who);
    let input: Mensaje = request.validate().await?;

    let (id, nuevo) = db::transaction(async |_| {
        let station = stations::resolve(&agent.credential, &input.who).await?;
        // Un reintento no cuenta en el tope ni se guarda dos veces.
        if let Some(event) = events::repeated(station.id, "agent", &input.client_id).await? {
            return Ok((event.id, false));
        }
        let key = format!("say:{}", station.id);
        if let Some(seconds) = intentos.blocked(&key, PER_HOUR) {
            return Err(aviso(
                429,
                format!(
                    "Ya escribió {PER_HOUR} mensajes en la última hora. Junte lo que falta en uno solo y mándelo más tarde."
                ),
            )
            .with_header("retry-after", seconds.to_string()));
        }
        if let Some(reply_to) = input.reply_to {
            let event = events::belongs(station.id, reply_to, "reply_to").await?;
            abortar_si(
                !matches!(event.kind.as_str(), "message" | "task"),
                422,
                "Revise estos datos y vuelva a intentar: reply_to.",
            )?;
            events::answered(station.id, reply_to).await?;
        }
        let new = New {
            kind: "message",
            author: "agent",
            text: Some(input.text.clone()),
            reply_to: input.reply_to,
            client_id: Some(input.client_id.clone()),
            ..New::default()
        };
        let id = events::add(station.id, new).await?;
        intentos.hit(&key, 3600);
        notifier::agent_message(&station, id, &input.text).await?;

        Ok((id, true))
    })
    .await?;
    let status = if nuevo { StatusCode::CREATED } else { StatusCode::OK };

    Ok((status, Json(json!({ "id": id }))).into_response())
}

/// Rechaza una tarea que la persona asignó y nadie tomó.
pub async fn decline(
    Extension(agent): Extension<Agent>,
    Params(id): Params<i64>,
    mut request: Request,
) -> laravel::Result<Response> {
    request.transform_input(stations::complete_who);
    let input: Rechazo = request.validate().await?;

    db::transaction(async |_| {
        let station = stations::resolve(&agent.credential, &input.who).await?;
        let task = events::find(station.id, id).await?;
        abortar_si(
            task.is_none_or(|task| task.kind != "task"),
            404,
            "Esa tarea no existe en este puesto.",
        )?;
        let deleted = Card::query()
            .filter(Card::station_id.eq(station.id))
            .filter(Card::assigned.eq(true))
            .filter(Card::task_event_id.eq(id))
            .delete()
            .await?;
        abortar_si(deleted == 0, 409, "Esa tarea ya se tomó o se rechazó.")?;
        events::answered(station.id, id).await?;
        let new = New {
            kind: "task_declined",
            author: "agent",
            text: Some(input.reason.clone()),
            reply_to: Some(id),
            ..New::default()
        };
        events::add(station.id, new).await?;

        Ok(())
    })
    .await?;

    Ok(Json(json!({ "ok": true })).into_response())
}
