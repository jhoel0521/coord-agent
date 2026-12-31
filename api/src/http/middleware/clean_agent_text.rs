//! El texto de un agente es un dato: se limpia una sola vez, al entrar a `/v1`.
use axum::body::{Body, to_bytes};
use laravel::http::{Next, Request, Response, middleware};
use serde_json::{Map, Value};

use crate::coord::aviso::aviso;
use crate::http::middleware::php::invisible;

const MAX_BYTES: usize = 256 * 1024;
/// Los campos (último tramo de la clave) que conservan saltos y tabulaciones.
const MULTILINE: [&str; 9] = [
    "note", "summary", "question", "context", "example", "detail", "result", "text", "reason",
];
const SIN_JSON: &str = "Envíe el pedido como JSON en UTF-8.";
const NOT_UTF8: &str = "El texto tiene que estar en UTF-8. Guárdelo así y vuelva a enviarlo.";

#[middleware]
pub async fn clean_agent_text(mut request: Request, next: Next) -> laravel::Result<Response> {
    let largo = request.header("content-length").and_then(|v| v.parse::<usize>().ok());
    if largo.is_some_and(|largo| largo > MAX_BYTES) {
        return Err(aviso(
            413,
            "El pedido es demasiado grande (más de 256 KB). Mande textos más cortos.",
        ));
    }
    if !matches!(request.method().as_str(), "GET" | "HEAD" | "OPTIONS" | "TRACE") {
        // `isJson` de PHP.
        if !request
            .header("content-type")
            .is_some_and(|tipo| tipo.contains("/json") || tipo.contains("+json"))
        {
            return Err(aviso(422, SIN_JSON));
        }
        request = strict_json(request).await?;
    }
    // El framework cambiaría en silencio los bytes malos por «�»: se miran antes.
    if request.uri().query().is_some_and(|query| !utf8_query(query)) {
        return Err(aviso(422, NOT_UTF8));
    }
    // Alcanza el cuerpo y la consulta, después de los recortes globales.
    request.transform_input(clean);

    Ok(next.run(request).await)
}

/// Como PHP, el cuerpo tiene que ser un objeto o una lista. El framework deja pasar el cuerpo vacío,
/// los valores sueltos y los escapes que no forman un carácter, y después los lee como si nada.
async fn strict_json(mut request: Request) -> laravel::Result<Request> {
    request.load_input().await?;
    let (parts, body) = request.into_http().into_parts();
    let bytes = to_bytes(body, MAX_BYTES).await?;
    if !matches!(serde_json::from_slice(&bytes), Ok(Value::Object(_) | Value::Array(_))) {
        return Err(aviso(422, SIN_JSON));
    }

    // Lo ya leído viaja en las extensiones; el cuerpo vuelve por si alguien lo pide entero.
    Ok(Request::from_http(axum::http::Request::from_parts(
        parts,
        Body::from(bytes),
    )))
}

fn utf8_query(query: &str) -> bool {
    let mut rest = query.as_bytes();
    let mut decoded = Vec::with_capacity(rest.len());
    while let Some((&byte, mut tail)) = rest.split_first() {
        let digit = |b: u8| char::from(b).to_digit(16);
        match (byte, tail) {
            (b'%', [high, low, after @ ..]) if digit(*high).is_some() && digit(*low).is_some() => {
                decoded.push((digit(*high).unwrap_or(0) * 16 + digit(*low).unwrap_or(0)) as u8);
                tail = after;
            }
            _ => decoded.push(byte),
        }
        rest = tail;
    }

    std::str::from_utf8(&decoded).is_ok()
}

fn clean(input: &mut Map<String, Value>) {
    for (key, value) in input {
        clean_value(key, value);
    }
}

fn clean_value(key: &str, value: &mut Value) {
    match value {
        Value::Object(map) => clean(map),
        // El último tramo de la clave de un elemento es su número: nunca es de varias líneas.
        Value::Array(list) => list.iter_mut().for_each(|item| clean_value("", item)),
        Value::String(text) => {
            let multiline = MULTILINE.contains(&key.rsplit('.').next().unwrap_or_default());
            let cleaned = clean_text(text, multiline);
            // Un texto vacío es un dato que no vino.
            *value = if cleaned.is_empty() {
                Value::Null
            } else {
                Value::String(cleaned)
            };
        }
        _ => {}
    }
}

fn clean_text(text: &str, multiline: bool) -> String {
    // Primero el recorte global de PHP, que quita de las puntas mucho más que el del framework.
    let text = text.trim_matches(invisible);
    // Controles, separadores de línea y los que cambian la dirección del texto. El que une emojis queda.
    let hidden = |c: char| c.is_control() || matches!(c, '\u{2028}'..='\u{202E}' | '\u{2066}'..='\u{2069}');

    let cleaned: String = if multiline {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        text.chars()
            .filter(|&c| matches!(c, '\n' | '\t') || !hidden(c))
            .collect()
    } else {
        let mut line = String::with_capacity(text.len());
        let mut in_break = false;
        for c in text.chars() {
            let is_break = matches!(c, '\t'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}');
            if is_break && !in_break {
                line.push(' ');
            } else if !is_break && !hidden(c) {
                line.push(c);
            }
            in_break = is_break;
        }
        line
    };

    cleaned.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limpia_como_php() {
        assert_eq!(clean_text("a\n\u{1}\nb", false), "a  b");
        assert_eq!(
            clean_text("uno\r\n\tdos\0\u{85}\u{2029}\u{2066}tres", false),
            "uno dos tres"
        );
        assert_eq!(
            clean_text("uno\r\n\tdos\0\u{85}\u{2029}\u{2066}tres", true),
            "uno\n\tdostres"
        );
        assert_eq!(
            clean_text("\u{200B}\u{1}\u{3000}a\u{202A}\u{202E}\u{2069}", false),
            "\u{3000}a"
        );
        // Solo invisibles es un texto vacío; en las puntas se quitan y en medio se quedan.
        assert_eq!(clean_text("\u{2060}\u{3164}\u{AD}\u{E0020}", false), "");
        assert_eq!(clean_text("\u{2800}a\u{200D}b\u{FFA0}", false), "a\u{200D}b");
        assert_eq!(clean_text("\u{1}\u{202E}", true), "");
        assert!(utf8_query("a=%C3%B1&b=%&c=%zz&d=%4"));
        assert!(!utf8_query("branch=%FF") && !utf8_query("x[]=%C3%28"));
    }
}
