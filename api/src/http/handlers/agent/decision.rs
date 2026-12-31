//! Preguntas de un agente.
use axum::Extension;
use laravel::container::Inject;
use laravel::db;
use laravel::model::update;
use laravel::prelude::{IntoResponse, Json, Request, Response, StatusCode};
use laravel::routing::Params;
use laravel::validation::Sometimes;
use serde_json::json;

use crate::coord::aviso::aviso;
use crate::coord::events::{self, New};
use crate::coord::presencia::Presencia;
use crate::coord::reglas::PhpBool;
use crate::coord::stations::{self, DecisionInput, Who};
use crate::coord::{fecha, notifier};
use crate::http::handlers::agent::report;
use crate::http::middleware::agent::Agent;
use crate::models::Decision;

/// El campo `who` del cuerpo. Se valida después de la pregunta, como en PHP.
#[laravel::input]
#[validate(anyone)]
pub struct ConQuien {
    pub who: Who,
}

#[laravel::input]
#[validate(anyone)]
struct Consulta {
    who: Who,
    /// Solo lo manda `coord wait`.
    #[validate(PhpBool)]
    listening: Sometimes<bool>,
}

#[laravel::input]
#[validate(anyone)]
pub struct Aplicada {
    #[validate(required, max_length(2000))]
    pub result: String,
    #[validate(present, datetime)]
    pub answered_at: Option<String>,
}

pub async fn store(Extension(agent): Extension<Agent>, mut request: Request) -> laravel::Result<Response> {
    request.transform_input(stations::complete_who);
    let input: DecisionInput = request.validate().await.map_err(report::fallo)?;
    let ConQuien { who }: ConQuien = request.validate().await?;

    let (decision, nueva) = db::transaction(async |_| {
        let station = stations::resolve(&agent.credential, &who).await?;
        stations::ask(&station, &input).await
    })
    .await?;
    if nueva {
        notifier::decision_created(&decision).await?;
    }

    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": decision.id, "status": estado(&decision) })),
    )
        .into_response())
}

pub async fn answers(
    Extension(agent): Extension<Agent>,
    presencia: Inject<Presencia>,
    mut request: Request,
) -> laravel::Result<Response> {
    request.transform_input(stations::complete_who);
    let Consulta { who, listening } = request.validate().await?;
    let station = if matches!(listening, Sometimes::Present(true)) {
        // Llega cada 5 s: no escribe en la base.
        let station = stations::find(&agent.credential, &who).await?;
        presencia.stations.mark(station.id);
        station
    } else {
        stations::resolve(&agent.credential, &who).await?
    };
    let body = json!({
        "answers": stations::answers(&station).await?,
        "pending": stations::pending(&station).await?,
        "inbox": events::inbox(station.id).await?,
    });

    Ok(Json(body).into_response())
}

pub async fn applied(
    Extension(agent): Extension<Agent>,
    Params(id): Params<i64>,
    mut request: Request,
) -> laravel::Result<Response> {
    request.transform_input(stations::complete_who);
    let cuerpo: Aplicada = request.validate().await?;
    let ConQuien { who }: ConQuien = request.validate().await?;
    // Ya validada: `datetime` asegura que se lea. Se compara el instante exacto, con microsegundos.
    let visto = match cuerpo.answered_at.as_deref() {
        Some(texto) => Some(fecha::leer(texto).ok_or_else(|| aviso(422, "La fecha de la respuesta no es válida."))?),
        None => None,
    };

    db::transaction(async |_| {
        let station = stations::resolve(&agent.credential, &who).await?;
        let Some(mut decision) = Decision::query()
            .filter(Decision::id.eq(id))
            .filter(Decision::station_id.eq(station.id))
            .first()
            .await?
        else {
            return Err(aviso(404, "Esa pregunta ya no existe en este puesto."));
        };

        // Con null solo se cierra una pregunta que sigue sin responder.
        let igual = match visto {
            None => decision.answered_at.is_none(),
            Some(visto) => decision.answered_at == Some(visto),
        };
        if !igual {
            return Err(aviso(409, "La respuesta cambió. Léala otra vez con «coord answers»."));
        }

        if decision.applied_at.is_none() {
            update!(decision {
                result: cuerpo.result.clone(),
                applied_at: fecha::ahora_us()
            })
            .await?;
            let mut data = json!({ "decision_id": decision.id });
            if decision.answered_at.is_none() {
                data["closed"] = true.into();
            }
            let new = New {
                kind: "applied",
                author: "agent",
                text: Some(cuerpo.result.clone()),
                data: Some(data),
                reply_to: decision.event_id,
                ..New::default()
            };
            events::add(station.id, new).await?;
        }

        Ok(Json(json!({ "id": decision.id, "status": "applied" })).into_response())
    })
    .await
}

/// Lo que ve el tablero y el agente: sin responder, respondida o aplicada.
fn estado(decision: &Decision) -> &'static str {
    if decision.applied_at.is_some() {
        "applied"
    } else if decision.answered_at.is_some() {
        "answered"
    } else {
        "pending"
    }
}
