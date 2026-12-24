//! Todo error sale como `{ "message": "…" }` en español. Va en el manejador de errores del framework
//! (no es un middleware) porque un error se dibuja tarde: así alcanza también las rutas que no
//! existen, los pánicos y las redirecciones de validación.
use laravel::errors::public_message;
use laravel::http::middleware::TokenMismatch;
use laravel::http::{IntoResponse, Json, Request, Response, StatusCode};
use laravel::validation::InvalidInput;
use serde_json::json;

use crate::coord::aviso::Aviso;
use crate::http::middleware::php::CACHE_CONTROL;

pub fn render(response: Response, error: &laravel::Error, _request: &Request) -> Response {
    let mut status = response.status().as_u16();
    if error.is::<TokenMismatch>() {
        status = 419;
    } else if error.is::<InvalidInput>() {
        status = 422;
    }
    // El framework responde 400 al JSON roto; la web y coord esperan 422.
    let broken_json = status == 400 && public_message(error).starts_with("Invalid JSON");
    if broken_json {
        status = 422;
    }

    let message = if let Some(aviso) = error.downcast_ref::<Aviso>() {
        aviso.0.clone()
    } else if let Some(invalid) = error.downcast_ref::<InvalidInput>() {
        let fields = invalid.errors().keys().cloned().collect::<Vec<_>>().join(", ");
        format!("Revise estos datos y vuelva a intentar: {fields}.")
    } else if broken_json {
        "Envíe el pedido como JSON en UTF-8.".to_owned()
    } else {
        default_message(status).to_owned()
    };

    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut clean = (status, Json(json!({ "message": message }))).into_response();
    for (name, value) in response.headers() {
        if !matches!(name.as_str(), "content-type" | "content-length" | "location") {
            clean.headers_mut().append(name.clone(), value.clone());
        }
    }

    if !clean.headers().contains_key("cache-control") {
        clean = clean.with_header("cache-control", CACHE_CONTROL);
    }

    clean
}

fn default_message(status: u16) -> &'static str {
    match status {
        401 => "Inicie sesión para continuar.",
        403 => "No tiene permiso para hacer esto.",
        404 => "No se encontró lo que pidió. Actualice e intente de nuevo.",
        405 => "Esta dirección no admite ese tipo de pedido.",
        409 => "Los datos cambiaron mientras tanto. Léalos otra vez e intente de nuevo.",
        410 => "Esto ya venció. Empiece de nuevo.",
        413 => "El pedido es demasiado grande (más de 256 KB). Mande textos más cortos.",
        419 => "La página caducó. Recárguela e intente de nuevo.",
        422 => "Revise los datos que envió.",
        429 => "Demasiados intentos. Espere un minuto y vuelva a probar.",
        _ => "Algo falló en el servidor. Intente de nuevo en un momento.",
    }
}
