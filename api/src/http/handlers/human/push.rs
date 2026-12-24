//! Avisos en este dispositivo.
use laravel::http::{IntoResponse, Json};
use laravel::model::create;
use laravel::prelude::{Request, Response};
use serde_json::{Value, json};

use crate::coord::aviso::{abortar_si, aviso};
use crate::coord::notifier;
use crate::coord::push::endpoint_allowed;
use crate::models::PushSubscription;

pub async fn store(request: Request) -> laravel::Result<Response> {
    let body: Value = request.json()?;
    let [endpoint, p256dh, auth] = fields(
        &body,
        [
            ("endpoint", "/endpoint", 700),
            ("keys.p256dh", "/keys/p256dh", 255),
            ("keys.auth", "/keys/auth", 255),
        ],
    )?;
    // El servidor envía a esta dirección: solo los servicios de avisos de los navegadores.
    abortar_si(
        !endpoint_allowed(&endpoint),
        422,
        "Este navegador usa un servicio de avisos que no se admite. Active los avisos desde Chrome, Edge, Firefox o Safari.",
    )?;

    PushSubscription::update_or_create(
        PushSubscription::endpoint.eq(endpoint.clone()),
        create!(PushSubscription { endpoint, p256dh, auth }),
    )
    .await?;

    Ok(ok())
}

pub async fn destroy(request: Request) -> laravel::Result<Response> {
    let endpoint = endpoint(&request)?;
    PushSubscription::query()
        .filter(PushSubscription::endpoint.eq(endpoint))
        .delete()
        .await?;

    Ok(ok())
}

/// Sale en el momento, sin mirar la hora: la persona lo está pidiendo.
pub async fn test(request: Request) -> laravel::Result<Response> {
    let endpoint = endpoint(&request)?;
    let subscription = PushSubscription::query()
        .filter(PushSubscription::endpoint.eq(endpoint))
        .first()
        .await?;
    let Some(subscription) = subscription else {
        return Err(aviso(
            404,
            "Primero active los avisos en este dispositivo y después pruebe.",
        ));
    };

    let message = notifier::message(
        "Aviso de prueba",
        "Los avisos funcionan en este dispositivo.",
        "/?tab=tablero",
        "prueba",
    );
    let status = notifier::send(&[subscription], &message).await?;
    abortar_si(
        !(200..300).contains(&status),
        422,
        "No se pudo entregar el aviso. Desactive los avisos en este dispositivo, actívelos otra vez y pruebe.",
    )?;

    Ok(ok())
}

fn endpoint(request: &Request) -> laravel::Result<String> {
    let body: Value = request.json()?;
    let [endpoint] = fields(&body, [("endpoint", "/endpoint", 700)])?;

    Ok(endpoint)
}

/// `required|string|max:N`; el mensaje nombra los campos en el orden de las reglas.
fn fields<const N: usize>(body: &Value, rules: [(&str, &str, usize); N]) -> laravel::Result<[String; N]> {
    let mut invalid = Vec::new();
    let values = rules.map(
        |(name, pointer, max)| match body.pointer(pointer).and_then(Value::as_str) {
            Some(text) if !text.is_empty() && text.chars().count() <= max => text.to_owned(),
            _ => {
                invalid.push(name);
                String::new()
            }
        },
    );
    abortar_si(
        !invalid.is_empty(),
        422,
        format!("Revise estos datos y vuelva a intentar: {}.", invalid.join(", ")),
    )?;

    Ok(values)
}

fn ok() -> Response {
    Json(json!({ "ok": true })).into_response()
}
