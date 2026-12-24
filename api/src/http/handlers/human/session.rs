//! Entrar y salir.
use laravel::container::Inject;
use laravel::http::{IntoResponse, Json, Request, Response};
use serde_json::json;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::config::coord::Coord;
use crate::coord::aviso::aviso;
use crate::http::handlers::agent::login::Campos;
use crate::http::middleware::limit::{Intentos, too_many};
use crate::http::middleware::person;

pub async fn show(request: Request) -> laravel::Result<Response> {
    let logged_in = person::check(request.session()?).await?;

    Ok(Json(json!({ "logged_in": logged_in })).into_response())
}

pub async fn store(intentos: Inject<Intentos>, request: Request) -> laravel::Result<Response> {
    let mut campos = Campos::leer(&request)?;
    let user = campos.texto("user", 2000);
    let password = campos.texto("password", 2000);
    campos.exigir()?;

    // Solo cuentan los fallos: acertar no gasta intentos.
    let key = format!("login-failed:{}", request.ip_network());
    if let Some(seconds) = intentos.blocked(&key, 5) {
        return Err(too_many(seconds));
    }

    let config = laravel::config();
    let coord = config.section::<Coord>();
    // Sin cortar en la primera diferencia: el tiempo de respuesta no dice cuál de los dos falló.
    let same = |a: &str, b: &str| Sha256::digest(a).as_slice().ct_eq(Sha256::digest(b).as_slice());
    let ok = same(&coord.admin_user, &user) & same(coord.admin_password.as_deref().unwrap_or_default(), &password);
    if person::fingerprint().is_none() || !bool::from(ok) {
        intentos.hit(&key, 60);
        return Err(aviso(401, "El usuario o la contraseña no son correctos."));
    }

    let session = request.session()?;
    person::close(session).await?;
    session.regenerate()?;
    person::open(session).await?;

    Ok(Json(json!({ "logged_in": true })).into_response())
}

pub async fn destroy(request: Request) -> laravel::Result<Response> {
    let session = request.session()?;
    person::close(session).await?;
    // Borra los datos y cambia también el token CSRF.
    session.invalidate()?;

    Ok(Json(json!({ "logged_in": false })).into_response())
}
