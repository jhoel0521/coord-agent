//! Pedidos a la API del tablero.

use std::fmt;
use std::path::Path;
use std::time::Duration;

use serde_json::Value;
use ureq::Agent;

use crate::{config, identity};

const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, PartialEq)]
pub enum Failure {
    /// Sin red, tiempo agotado, 5xx o una respuesta que no es de la API.
    Offline,
    /// La API contestó que no; `message` se le puede mostrar a la persona.
    Rejected { status: u16, message: String },
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Failure::Offline => f.write_str("El tablero no responde; vuelva a intentarlo más tarde"),
            Failure::Rejected { message, .. } => f.write_str(message),
        }
    }
}

impl std::error::Error for Failure {}

/// Pedido con la credencial guardada.
pub fn post(path: &str, json: &Value) -> Result<Value, Failure> {
    post_within(path, json, TIMEOUT)
}

/// Igual que `post`, con otro tiempo máximo para todo el pedido.
pub fn post_within(path: &str, json: &Value, timeout: Duration) -> Result<Value, Failure> {
    let (base, token) = credential()?;
    accepted(send(&base, path, Some(&token), Some(json), timeout)?)
}

/// Como `post`, pero un 4xx también llega como `Ok` con su código y el cuerpo entero
/// (el 409 de `start` trae `occupant`).
pub fn post_status(path: &str, json: &Value) -> Result<(u16, Value), Failure> {
    let (base, token) = credential()?;
    send(&base, path, Some(&token), Some(json), TIMEOUT)
}

pub fn get(path: &str) -> Result<Value, Failure> {
    let (base, token) = credential()?;
    accepted(send(&base, path, Some(&token), None, TIMEOUT)?)
}

/// Sin credencial, a una dirección dada: para el login. Devuelve el código,
/// como `post_status`, porque 200 y 202 significan cosas distintas.
pub fn post_to(base: &str, path: &str, json: &Value) -> Result<(u16, Value), Failure> {
    send(base, path, None, Some(json), TIMEOUT)
}

/// Convierte los 4xx en `Rejected`.
pub(crate) fn accepted((status, body): (u16, Value)) -> Result<Value, Failure> {
    if status < 300 {
        return Ok(body);
    }
    let message = body["message"].as_str().unwrap_or_default().into();
    Err(Failure::Rejected { status, message })
}

/// Solo `https://`, salvo en esta misma PC.
pub fn allowed_url(url: &str) -> bool {
    url.strip_prefix("https://").is_some_and(|rest| !rest.is_empty()) || is_local(url)
}

fn is_local(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    ["localhost", "127.0.0.1", "[::1]"].iter().any(|host| {
        authority.strip_prefix(host).is_some_and(|port| {
            port.is_empty()
                || port.strip_prefix(':').is_some_and(|p| p.parse::<u16>().is_ok())
        })
    })
}

fn credential() -> Result<(String, String), Failure> {
    let home = config::dir().map_err(not_connected_because)?;
    credential_in(&home, identity::tool().as_deref())
}

fn not_connected_because(error: anyhow::Error) -> Failure {
    Failure::Rejected { status: 401, message: format!("{error:#}") }
}

/// Dirección y credencial guardadas para la herramienta.
pub(crate) fn credential_in(home: &Path, tool: Option<&str>) -> Result<(String, String), Failure> {
    let config = config::load_in(home).map_err(not_connected_because)?;
    // Si el entorno no dice la herramienta y hay una sola conectada, es esa.
    let token = tool.or(config.only_tool()).and_then(|tool| config.credentials.get(tool));
    match (&config.url, token) {
        (Some(url), Some(token)) => Ok((url.clone(), token.clone())),
        _ => Err(Failure::Rejected {
            status: 401,
            message: "Esta PC no está conectada. Corra: coord login <dirección del tablero>".into(),
        }),
    }
}

/// `post_status` o `get` (sin `json`) con la credencial guardada en `home`.
pub(crate) fn authorized(
    home: &Path,
    tool: Option<&str>,
    path: &str,
    json: Option<&Value>,
) -> Result<(u16, Value), Failure> {
    let (base, token) = credential_in(home, tool)?;
    send(&base, path, Some(&token), json, TIMEOUT)
}

pub(crate) fn send(
    base: &str,
    path: &str,
    token: Option<&str>,
    json: Option<&Value>,
    timeout: Duration,
) -> Result<(u16, Value), Failure> {
    Client::for_url(base, timeout).send(base, path, token, json)
}

/// Guarda la conexión, para quien hace muchos pedidos seguidos.
pub struct Client(Agent);

impl Client {
    pub fn for_url(base: &str, timeout: Duration) -> Self {
        let mut builder = Agent::config_builder()
            .timeout_global(Some(timeout))
            // Los 4xx traen el motivo en el cuerpo, y la API nunca redirige.
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false);
        if is_local(base) {
            builder = builder.proxy(None);
        }
        Client(builder.build().into())
    }

    pub fn send(
        &self,
        base: &str,
        path: &str,
        token: Option<&str>,
        json: Option<&Value>,
    ) -> Result<(u16, Value), Failure> {
        exchange(&self.0, base, path, token, json)
    }
}

fn exchange(
    agent: &Agent,
    base: &str,
    path: &str,
    token: Option<&str>,
    json: Option<&Value>,
) -> Result<(u16, Value), Failure> {
    if !allowed_url(base) {
        return Err(Failure::Rejected {
            status: 400,
            message: "La dirección del tablero debe empezar con https://".into(),
        });
    }
    let url = format!("{}{path}", base.trim_end_matches('/'));
    let auth = token.map(|t| format!("Bearer {t}"));

    let response = match json {
        Some(json) => {
            let mut request = agent.post(&url).header("Accept", "application/json");
            if let Some(auth) = &auth {
                request = request.header("Authorization", auth);
            }
            request.send_json(json)
        }
        None => {
            let mut request = agent.get(&url).header("Accept", "application/json");
            if let Some(auth) = &auth {
                request = request.header("Authorization", auth);
            }
            request.call()
        }
    };
    let mut response = response.map_err(|_| Failure::Offline)?;
    let status = response.status().as_u16();
    let mut body: Value = response
        .body_mut()
        .read_to_string()
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .ok_or(Failure::Offline)?;

    // Laravel manda `[]` cuando no hay nada que decir.
    let from_api = match status {
        200..=299 => body.is_object() || body.is_array(),
        400..=499 => body["message"].is_string(),
        _ => false,
    };
    if !from_api {
        return Err(Failure::Offline);
    }
    clean(&mut body);
    Ok((status, body))
}

/// Casi todo lo que llega lo escribió algún agente: nada puede mover el cursor, invertir
/// el texto ni abrir una línea que parezca de `coord`. Solo conservan sus saltos la pregunta y
/// la respuesta de `answers[]` y el texto de `inbox[]`, que escribe la persona.
fn clean(body: &mut Value) {
    fn walk(value: &mut Value, multiline: bool) {
        match value {
            Value::String(text) => *text = clean_text(text, multiline),
            Value::Array(list) => list.iter_mut().for_each(|v| walk(v, false)),
            Value::Object(map) => map.values_mut().for_each(|v| walk(v, false)),
            _ => {}
        }
    }
    const MULTILINE: [(&str, &[&str]); 2] = [("answers", &["question", "answer"]), ("inbox", &["text"])];
    let apart = MULTILINE.map(|(name, keep)| (name, keep, body.get_mut(name).map(Value::take)));
    walk(body, false);
    for (name, keep, list) in apart {
        let Some(mut list) = list else { continue };
        match &mut list {
            Value::Array(items) => {
                for item in items {
                    match item {
                        Value::Object(map) => {
                            map.iter_mut().for_each(|(key, v)| walk(v, keep.contains(&key.as_str())));
                        }
                        other => walk(other, false),
                    }
                }
            }
            other => walk(other, false),
        }
        body[name] = list;
    }
}

fn clean_text(text: &str, multiline: bool) -> String {
    text.chars()
        .filter_map(|c| match c {
            '\n' | '\t' if multiline => Some(c),
            // En CRLF basta el salto; suelto, `\r` reescribiría la línea.
            '\r' if multiline => None,
            '\n' | '\r' | '\t' | '\u{2028}' | '\u{2029}' => Some(' '),
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => None,
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::thread;

    use serde_json::json;

    use super::*;

    /// Servidor falso: contesta en orden y anota cada pedido (cabeceras y cuerpo).
    pub(crate) fn fake(responses: &[(u16, &str)]) -> (String, thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let responses: Vec<(u16, String)> =
            responses.iter().map(|(s, b)| (*s, b.to_string())).collect();
        let handle = thread::spawn(move || {
            responses
                .into_iter()
                .map(|(status, body)| serve(&listener, &format!("{status} X"), &body))
                .collect()
        });
        (url, handle)
    }

    /// Atiende un solo pedido; devuelve la dirección y lo que llegó.
    fn server(status: &str, body: &str) -> (String, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let body = body.to_string();
        let status = status.to_string();
        let handle = thread::spawn(move || serve(&listener, &status, &body));
        (url, handle)
    }

    fn serve(listener: &TcpListener, status: &str, body: &str) -> String {
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let (mut head, mut length) = (String::new(), 0);
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let line = line.to_ascii_lowercase();
            if let Some(value) = line.strip_prefix("content-length:") {
                length = value.trim().parse().unwrap();
            }
            if line.trim().is_empty() {
                break;
            }
            head.push_str(&line);
        }
        let mut sent = vec![0; length];
        reader.read_exact(&mut sent).unwrap();
        stream.write_all(response.as_bytes()).unwrap();
        head + &String::from_utf8(sent).unwrap()
    }

    fn answer(status: &str, body: &str) -> Result<(u16, Value), Failure> {
        let (url, handle) = server(status, body);
        let result = post_to(&url, "/api/v1/x", &json!({}));
        handle.join().unwrap();
        result
    }

    #[test]
    fn reads_the_api_answers() {
        assert_eq!(answer("200 OK", r#"{"a":1}"#), Ok((200, json!({"a": 1}))));
        assert_eq!(answer("202 Accepted", "{}"), Ok((202, json!({}))));
        assert_eq!(answer("200 OK", "[]"), Ok((200, json!([]))));
        let busy = r#"{"message":"Ocupado","occupant":{"session":"s-2"}}"#;
        let (status, body) = answer("409 Conflict", busy).unwrap();
        assert_eq!((status, &body["occupant"]["session"]), (409, &json!("s-2")));
        assert_eq!(
            accepted((status, body)),
            Err(Failure::Rejected { status: 409, message: "Ocupado".into() })
        );
        assert_eq!(accepted((200, json!({}))), Ok(json!({})));
    }

    #[test]
    fn only_the_persons_answers_keep_line_breaks() {
        let dirty = "a\r\n\tb\u{1b}\u{9b}\u{2028}c\u{202e}d\u{2066}e";
        let sent = json!({
            "message": dirty,
            "stations": [{"doing": [dirty]}],
            "answers": [{"question": dirty, "answer": dirty, "key": dirty}],
            "inbox": [{"text": dirty, "title": dirty}],
        });
        let (_, body) = answer("200 OK", &sent.to_string()).unwrap();
        let line = "a  \tb cde".replace('\t', " ");
        assert_eq!(body["message"], line);
        assert_eq!(body["stations"][0]["doing"][0], line);
        assert_eq!(body["answers"][0]["key"], line);
        for field in ["question", "answer"] {
            assert_eq!(body["answers"][0][field], "a\n\tb cde");
        }
        assert_eq!(body["inbox"][0]["text"], "a\n\tb cde");
        assert_eq!(body["inbox"][0]["title"], line);
        // También sin `answers`, y sin inventar los que no vinieron.
        let (_, body) = answer("200 OK", &json!({"inbox": [{"text": dirty}]}).to_string()).unwrap();
        assert_eq!(body, json!({"inbox": [{"text": "a\n\tb cde"}]}));
    }

    #[test]
    fn anything_else_is_offline() {
        for (status, body) in [
            ("500 Internal Server Error", r#"{"message":"x"}"#),
            ("200 OK", "<html>desplegando</html>"),
            ("404 Not Found", "404 page not found"),
            ("404 Not Found", r#"{"error":"x"}"#),
            ("422 Unprocessable Entity", "[]"),
            ("200 OK", "1"),
            ("302 Found\r\nLocation: http://127.0.0.1:1/", "{}"),
        ] {
            assert_eq!(answer(status, body), Err(Failure::Offline), "{status} {body}");
        }
        let closed = {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            format!("http://{}", listener.local_addr().unwrap())
        };
        assert_eq!(post_to(&closed, "/x", &json!({})), Err(Failure::Offline));
    }

    #[test]
    fn gives_up_on_a_silent_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let start = std::time::Instant::now();
        let result = send(&url, "/x", None, None, Duration::from_millis(300));
        assert_eq!(result, Err(Failure::Offline));
        assert!(start.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn sends_token_and_json() {
        let (url, handle) = server("200 OK", "{}");
        send(&url, "/api/v1/x", Some("secreto"), Some(&json!({"k": 7})), TIMEOUT).unwrap();
        let request = handle.join().unwrap();
        assert!(request.starts_with("post /api/v1/x "), "{request}");
        assert!(request.contains("authorization: bearer secreto"), "{request}");
        assert!(request.contains("accept: application/json"), "{request}");
        let body = &request[request.find('{').unwrap()..];
        assert_eq!(serde_json::from_str::<Value>(body).unwrap(), json!({"k": 7}));
    }

    #[test]
    fn only_https_or_localhost() {
        for url in ["https://tablero.example", "http://localhost:8000", "http://127.0.0.1", "http://[::1]:80/x"] {
            assert!(allowed_url(url), "{url}");
        }
        for url in [
            "http://tablero.example",
            "http://localhost.example",
            "http://localhost:80@tablero.example",
            "tablero.example",
            "https://",
        ] {
            assert!(!allowed_url(url), "{url}");
        }
    }
}
