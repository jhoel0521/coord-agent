//! Los ajustes de la persona.
use laravel::db;
use laravel::prelude::{IntoResponse, Json, Request, Response};
use serde_json::{Value, json};

use crate::coord::aviso::abortar_si;
use crate::coord::{leases, notifier, settings};

#[laravel::input]
#[validate(anyone)]
pub struct Orden {
    // Sin `required`: la lista vacía quita el orden.
    #[validate(present, max_items(50), distinct, each(required, max_length(255)))]
    pub projects: Vec<String>,
}

pub async fn update(request: Request) -> laravel::Result<Response> {
    let input: Value = request.parse()?;
    let mode = input["mode"]
        .as_str()
        .filter(|m| matches!(*m, "auto" | "away" | "available"));
    let from = input["quiet_from"].as_str().filter(|t| is_time(t));
    let to = input["quiet_to"].as_str().filter(|t| is_time(t));

    let invalid: Vec<&str> = [("mode", mode), ("quiet_from", from), ("quiet_to", to)]
        .iter()
        .filter(|(_, value)| value.is_none())
        .map(|(field, _)| *field)
        .collect();
    let fields = invalid.join(", ");
    abortar_si(
        !invalid.is_empty(),
        422,
        format!("Revise estos datos y vuelva a intentar: {fields}."),
    )?;

    let data = json!({ "mode": mode, "quiet_from": from, "quiet_to": to });
    db::transaction(async |_| {
        for key in ["mode", "quiet_from", "quiet_to"] {
            settings::put(key, data[key].clone()).await?;
        }
        Ok(())
    })
    .await?;

    if !settings::reloj().await?.quiet(laravel::now().timestamp()) {
        notifier::person_is_back().await?;
    }

    Ok(Json(data).into_response())
}

pub async fn project_order(request: Request) -> laravel::Result<Response> {
    let Orden { projects }: Orden = request.validate().await?;
    db::transaction(async |_| {
        settings::put("project_order", json!(projects)).await?;
        leases::advance_waiting().await
    })
    .await?;

    Ok(Json(json!({ "project_order": projects })).into_response())
}

/// `date_format:H:i`: dos cifras cada parte.
fn is_time(text: &str) -> bool {
    matches!(
        text.as_bytes(),
        [b'0'..=b'1', b'0'..=b'9', b':', b'0'..=b'5', b'0'..=b'9']
            | [b'2', b'0'..=b'3', b':', b'0'..=b'5', b'0'..=b'9']
    )
}
