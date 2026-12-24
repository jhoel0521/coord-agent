//! Aprobar o rechazar una PC.
use laravel::db;
use laravel::http::{IntoResponse, Json, Request, Response};
use laravel::model::update;
use laravel::routing::Params;
use serde_json::json;

use crate::coord::aviso::{abortar_si, aviso};
use crate::coord::solo;
use crate::http::handlers::agent::login::{Campos, vencido};
use crate::models::{Host, LoginRequest};

pub async fn show(Params(user_code): Params<String>) -> laravel::Result<Response> {
    let login = pending(&user_code).await?;
    // Primero el nombre repetido: es la señal de que puede no ser la PC que parece.
    let name_taken = Host::query()
        .filter(Host::name.eq(login.host_name.clone()))
        .filter(Host::machine_id.ne(login.machine_id.clone()))
        .first()
        .await?;
    let pc = if name_taken.is_some() {
        "name_taken"
    } else if Host::query()
        .filter(Host::machine_id.eq(login.machine_id.clone()))
        .first()
        .await?
        .is_some()
    {
        "known"
    } else {
        "new"
    };
    let mut body = solo(&login, &["host_name", "os", "tool", "profile", "created_at"]);
    body["pc"] = pc.into();

    Ok(Json(body).into_response())
}

pub async fn update(Params(user_code): Params<String>, request: Request) -> laravel::Result<Response> {
    let mut campos = Campos::leer(&request)?;
    let approve = campos.booleano("approve");
    campos.exigir()?;
    let status = if approve { "approved" } else { "rejected" };

    db::transaction(async |_| {
        let mut login = pending(&user_code).await?;
        update!(login {
            status: status.to_owned()
        })
        .await?;

        Ok(())
    })
    .await?;

    Ok(Json(json!({ "ok": true })).into_response())
}

async fn pending(user_code: &str) -> laravel::Result<LoginRequest> {
    let login = LoginRequest::query()
        .filter(LoginRequest::user_code.eq(user_code.to_ascii_uppercase()))
        .first()
        .await?;
    let Some(login) = login else {
        return Err(aviso(
            404,
            "Ese código no existe. Compárelo con el que muestra la terminal.",
        ));
    };
    abortar_si(
        vencido(login.expires_at),
        410,
        "El código venció. Pida al agente que empiece de nuevo.",
    )?;
    abortar_si(login.status != "pending", 409, "Este código ya fue respondido.")?;

    Ok(login)
}
