//! `coord login`: la persona aprueba un código desde el tablero.

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail};
use serde_json::{Value, json};

use crate::config;
use crate::http::{self, Failure};
use crate::identity::Context;

pub fn run(url: &str, tool: Option<&str>) -> i32 {
    let result = Context::real()
        .and_then(|ctx| login(&ctx, url, tool, &mut std::io::stdout(), &open_browser));
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error:#}");
            1
        }
    }
}

fn login(
    ctx: &Context,
    url: &str,
    tool: Option<&str>,
    out: &mut dyn Write,
    open: &dyn Fn(&str),
) -> Result<()> {
    let url = url.trim().trim_end_matches('/');
    let url = if url.contains("://") { url.to_string() } else { format!("https://{url}") };
    if !http::allowed_url(&url) {
        bail!("La dirección del tablero debe empezar con https://");
    }
    let tool = match tool.map(|t| t.trim().to_ascii_lowercase()).filter(|t| !t.is_empty()) {
        Some(t) if t == "claude" => "claude-code".to_string(),
        Some(t) => t,
        None => ctx.tool().context(
            "No se sabe qué herramienta se conecta. Agregue --tool claude-code, codex, opencode o gemini",
        )?,
    };

    let mut config = config::load_in(&ctx.home)?;
    if config.url.as_deref() == Some(url.as_str())
        && let Some(token) = config.credentials.get(&tool)
    {
        match http::send(&url, "/api/v1/status", Some(token), None, Duration::from_secs(10))
            .and_then(http::accepted)
        {
            Ok(_) => {
                writeln!(out, "Esta PC ya está conectada.")?;
                return Ok(());
            }
            // La credencial ya no sirve: se pide otra.
            Err(Failure::Rejected { status: 401 | 403, .. }) => {}
            Err(error) => bail!("No se pudo comprobar la conexión. {error}"),
        }
    }
    config.ensure_machine_id()?;
    config::save_in(&ctx.home, &config)?;

    let host_name = sysinfo::System::host_name().unwrap_or_else(|_| "PC sin nombre".into());
    let mut request = json!({
        "machine_id": config.machine_id,
        "host_name": host_name,
        "os": std::env::consts::OS,
        "tool": tool,
    });
    if tool == "claude-code"
        && let Some(profile) = ctx.profile()
    {
        request["profile"] = profile.into();
    }
    let answer = http::post_to(&url, "/api/v1/login", &request).and_then(http::accepted)?;
    let (device_code, user_code, verify_url) = match (
        answer["device_code"].as_str(),
        answer["user_code"].as_str(),
        answer["verify_url"].as_str(),
    ) {
        (Some(d), Some(u), Some(v)) => (d, u, v),
        _ => bail!("El tablero contestó algo que no se entiende"),
    };
    let interval = Duration::from_secs(answer["interval"].as_u64().unwrap_or(3));
    let expires = Duration::from_secs(answer["expires_in"].as_u64().unwrap_or(600));

    writeln!(out, "Abra   {verify_url}")?;
    writeln!(out, "Código {user_code}")?;
    writeln!(out, "Esperando su aprobación…")?;
    // Un agente lo lee mientras el comando sigue esperando.
    out.flush()?;
    if http::allowed_url(verify_url) {
        open(verify_url);
    }

    let token = wait_for_token(&url, device_code, interval, expires)?;
    save(ctx, url, &tool, token)?;
    writeln!(out, "Listo: {tool} quedó conectado en esta PC.")?;
    Ok(())
}

fn wait_for_token(url: &str, device_code: &str, interval: Duration, expires: Duration) -> Result<String> {
    const EXPIRED: &str = "El código venció. Corra «coord login» otra vez";
    let deadline = Instant::now() + expires;
    let request = json!({ "device_code": device_code });
    while Instant::now() < deadline {
        std::thread::sleep(interval);
        match http::post_to(url, "/api/v1/login/token", &request) {
            Ok((200, body)) => {
                return body["token"]
                    .as_str()
                    .map(str::to_string)
                    .context("El tablero aprobó pero no mandó la credencial. Corra «coord login» otra vez");
            }
            Ok((403, _)) => bail!("La persona rechazó la conexión"),
            Ok((410, _)) => bail!(EXPIRED),
            // Todavía pendiente, demasiados pedidos o un corte: se sigue esperando.
            Ok((200..=299 | 429, _)) | Err(Failure::Offline) => {}
            Ok((status, body)) => bail!("{} ({status})", message(&body)),
            Err(error) => return Err(error.into()),
        }
    }
    bail!(EXPIRED)
}

fn message(body: &Value) -> &str {
    body["message"].as_str().unwrap_or("El tablero no aceptó la conexión")
}

fn save(ctx: &Context, url: String, tool: &str, token: String) -> Result<()> {
    // Se vuelve a leer: otra sesión pudo escribir mientras esperábamos.
    let mut config = config::load_in(&ctx.home)?;
    if config.url.as_ref() != Some(&url) {
        // Las credenciales de otro tablero no sirven en este.
        config.credentials.clear();
        config.url = Some(url);
    }
    config.credentials.insert(tool.to_string(), token);
    config::save_in(&ctx.home, &config)
}

/// Sin intérprete de por medio, para que un `&` de la dirección no sea otro comando.
fn open_browser(url: &str) {
    let mut command = if cfg!(windows) {
        let mut c = Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else if cfg!(target_os = "macos") {
        Command::new("open")
    } else {
        Command::new("xdg-open")
    };
    // Si no se puede abrir, la persona usa el enlace.
    let _ = command
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::http::tests::fake;
    use crate::identity::tests::{CLAUDE, clean, connect, context};

    const CODE: &str = r#"{"device_code":"d","user_code":"WXYZ-2345","verify_url":"https://tablero.example/activar?codigo=WXYZ-2345","interval":0,"expires_in":600}"#;

    fn attempt(ctx: &Context, url: &str) -> (Result<()>, String, Vec<String>) {
        let mut out = Vec::new();
        let opened = RefCell::new(Vec::new());
        let result = login(ctx, url, None, &mut out, &|u| opened.borrow_mut().push(u.to_string()));
        (result, String::from_utf8(out).unwrap(), opened.into_inner())
    }

    #[test]
    fn approved_login_saves_the_credential() {
        let ctx = context("login-ok", &CLAUDE);
        let (url, server) = fake(&[
            (201, CODE),
            (202, r#"{"message":"Falta aprobar"}"#),
            (502, "cortado"),
            (429, r#"{"message":"Despacio"}"#),
            (200, r#"{"token":"tok-secreto","host":"PC-1","tool":"claude-code"}"#),
        ]);
        let (result, out, opened) = attempt(&ctx, &url);
        result.unwrap();
        let requests = server.join().unwrap();
        assert!(requests[0].contains(r#""tool": "claude-code""#), "{}", requests[0]);
        assert!(out.contains("WXYZ-2345") && out.contains("/activar?codigo="), "{out}");
        assert!(!out.contains("tok-secreto"), "{out}");
        assert_eq!(opened.len(), 1);
        let config = config::load_in(&ctx.home).unwrap();
        assert_eq!(config.url.as_deref(), Some(url.as_str()));
        assert_eq!(config.credentials["claude-code"], "tok-secreto");
        assert_eq!(config.machine_id.len(), 32);
        clean(ctx);
    }

    #[test]
    fn rejected_or_expired_saves_nothing() {
        for (status, word) in [(403, "rechazó"), (410, "venció")] {
            let ctx = context("login-no", &CLAUDE);
            let (url, server) = fake(&[(201, CODE), (status, r#"{"message":"no"}"#)]);
            let error = attempt(&ctx, &url).0.unwrap_err();
            server.join().unwrap();
            assert!(error.to_string().contains(word), "{error}");
            let config = config::load_in(&ctx.home).unwrap();
            assert!(config.credentials.is_empty() && config.url.is_none());
            clean(ctx);
        }
    }

    #[test]
    fn already_connected_does_not_ask_again() {
        let ctx = context("login-again", &CLAUDE);
        let (url, server) = fake(&[(200, "{}")]);
        connect(&ctx, &url, "claude-code");
        let (result, out, opened) = attempt(&ctx, &url);
        result.unwrap();
        assert!(server.join().unwrap()[0].starts_with("get /api/v1/status "));
        assert!(out.contains("ya está conectada") && opened.is_empty(), "{out}");
        clean(ctx);
    }

    #[test]
    fn revoked_credential_asks_again() {
        let ctx = context("login-revoked", &CLAUDE);
        let (url, server) = fake(&[
            (401, r#"{"message":"no"}"#),
            (201, CODE),
            (200, r#"{"token":"nuevo"}"#),
        ]);
        connect(&ctx, &url, "claude-code");
        attempt(&ctx, &url).0.unwrap();
        server.join().unwrap();
        assert_eq!(config::load_in(&ctx.home).unwrap().credentials["claude-code"], "nuevo");
        clean(ctx);
    }

    #[test]
    fn plain_http_is_refused() {
        let ctx = context("login-http", &CLAUDE);
        let error = attempt(&ctx, "http://tablero.example").0.unwrap_err();
        assert!(error.to_string().contains("https://"));
        clean(ctx);
    }
}
