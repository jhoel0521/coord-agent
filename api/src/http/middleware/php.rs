//! Lo que PHP hace con todo pedido y el framework no: cabeceras, ids de ruta, recorte y cuerpo vacío.
use axum::body::{Body, to_bytes};
use laravel::http::{IntoResponse, Json, Next, Request, Response, middleware};
use serde_json::{Map, Value};

use crate::coord::aviso::aviso;

/// Symfony lo pone en toda respuesta que no diga otra cosa.
pub const CACHE_CONTROL: &str = "no-cache, private";

/// Las cabeceras que Symfony agrega solo: caché, `Expires` en las cookies y el tipo de un `OPTIONS`.
#[middleware]
pub async fn symfony_headers(request: Request, next: Next) -> laravel::Result<Response> {
    let options = request.method().as_str() == "OPTIONS";
    let mut response = next.run(request).await;
    add_expires(&mut response);
    if options && response.status().as_u16() == 200 && !response.headers().contains_key("content-type") {
        response = response.with_header("content-type", "text/html; charset=utf-8");
    }
    if response.headers().contains_key("cache-control") {
        return Ok(response);
    }

    Ok(response.with_header("cache-control", CACHE_CONTROL))
}

/// PHP manda `Expires` junto a `Max-Age`; el framework, solo el segundo.
fn add_expires(response: &mut Response) {
    let cookies: Vec<String> = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_owned))
        .collect();
    if cookies.is_empty() {
        return;
    }
    let now = laravel::now().timestamp().as_second();
    let headers = response.headers_mut();
    headers.remove("set-cookie");
    for mut cookie in cookies {
        let max_age = cookie
            .split(';')
            .find_map(|part| part.trim().strip_prefix("Max-Age=")?.parse::<i64>().ok());
        if let Some(seconds) = max_age
            && !cookie.contains("Expires=")
            && let Ok(until) = jiff::Timestamp::from_second(now.saturating_add(seconds))
        {
            cookie.push_str(&until.strftime("; Expires=%a, %d %b %Y %H:%M:%S GMT").to_string());
        }
        if let Ok(value) = cookie.parse() {
            headers.append("set-cookie", value);
        }
    }
}

/// `/up` es una ruta como las demás, igual que en PHP: contesta según lo que se le pida.
pub async fn up(request: Request) -> Response {
    if request.expects_json() {
        return Json(serde_json::json!({ "status": "up" })).into_response();
    }

    Response::new("").with_header("content-type", "text/html; charset=utf-8")
}

/// El `whereNumber` de las rutas de PHP: con un id que no es número la ruta no existe, y eso se
/// contesta antes de pedir credencial o sesión.
#[middleware]
pub async fn where_number(request: Request, next: Next) -> laravel::Result<Response> {
    if bad_id(request.uri().path()) {
        return Err(aviso(404, "No se encontró lo que pidió. Actualice e intente de nuevo."));
    }

    Ok(next.run(request).await)
}

fn bad_id(path: &str) -> bool {
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    let id = match parts[..] {
        ["api", "v1", "decisions", id, "applied"] | ["api", "v1", "leases", id, "beat" | "end" | "next"] => id,
        ["api", "v1", "tasks", id, "decline"] => id,
        ["api", "ui", "decisions", id, "answer"] | ["api", "ui", "leases", id, "next"] => id,
        ["api", "ui", "chats", id, "events" | "messages" | "read"] => id,
        [
            "api",
            "ui",
            "decisions" | "hosts" | "credentials" | "stations" | "leases",
            id,
        ] => id,
        _ => return false,
    };

    !id.bytes().all(|b| b.is_ascii_digit())
}

/// Para la web: un cuerpo vacío es un objeto vacío (así el 422 nombra los campos) y los textos se
/// recortan como en PHP. A los agentes les hace lo suyo `clean_agent_text`.
#[middleware]
pub async fn web_input(mut request: Request, next: Next) -> laravel::Result<Response> {
    if !matches!(request.method().as_str(), "GET" | "HEAD" | "OPTIONS" | "TRACE") {
        request = as_object(request).await?;
    }
    request.transform_input(trim);

    Ok(next.run(request).await)
}

/// PHP toma como `{}` un cuerpo vacío o un JSON que no se entiende, y la validación nombra los campos.
async fn as_object(request: Request) -> laravel::Result<Request> {
    let (mut parts, body) = request.into_http().into_parts();
    let mut bytes = to_bytes(body, 256 * 1024).await?;
    let json = parts
        .headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.contains("json"));
    let broken = json && !matches!(serde_json::from_slice(&bytes), Ok(Value::Object(_) | Value::Array(_)));
    if bytes.is_empty() || broken {
        bytes = "{}".into();
        parts
            .headers
            .insert("content-type", axum::http::HeaderValue::from_static("application/json"));
        parts.headers.remove("content-length");
    }

    Ok(Request::from_http(axum::http::Request::from_parts(
        parts,
        Body::from(bytes),
    )))
}

fn trim(input: &mut Map<String, Value>) {
    for (key, value) in input {
        if !matches!(key.as_str(), "password" | "current_password" | "password_confirmation") {
            trim_value(value);
        }
    }
}

fn trim_value(value: &mut Value) {
    match value {
        Value::Object(map) => trim(map),
        Value::Array(list) => list.iter_mut().for_each(trim_value),
        Value::String(text) => {
            let trimmed = text.trim_matches(invisible);
            *value = if trimmed.is_empty() {
                Value::Null
            } else {
                Value::String(trimmed.to_owned())
            };
        }
        _ => {}
    }
}

/// `Str::trim` de PHP: los espacios, el nulo y sus `INVISIBLE_CHARACTERS`.
pub(crate) fn invisible(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '\0' | '\u{AD}' | '\u{34F}' | '\u{61C}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}' | '\u{180E}'
                | '\u{200B}'..='\u{200F}' | '\u{2060}'..='\u{2065}' | '\u{206A}'..='\u{206F}' | '\u{2800}' | '\u{3164}'
                | '\u{FEFF}' | '\u{FFA0}' | '\u{1D159}' | '\u{1D173}'..='\u{1D17A}' | '\u{E0020}'
        )
}
