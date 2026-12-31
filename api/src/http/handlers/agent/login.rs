//! Conectar una PC: pedir el código y canjearlo.
use laravel::db;
use laravel::http::{IntoResponse, Json, Request, Response, StatusCode};
use laravel::model::{create, update};
use laravel::time::ToSpan;
use laravel::time::civil::DateTime;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::coord::aviso::{abortar_si, aviso};
use crate::coord::fecha;
use crate::http::middleware::agent::hex;
use crate::models::{Credential, Host, LoginRequest};

const MINUTES: i64 = 10;

/// Sin vocales ni signos que se confundan al compararlos a ojo.
const LETTERS: &[u8] = b"BCDFGHJKLMNPQRSTVWXZ23456789";

/// El `validate()` de PHP para los pedidos de entrar: junta todos los campos malos, en orden.
pub(crate) struct Campos {
    input: Value,
    malos: Vec<&'static str>,
}

impl Campos {
    pub(crate) fn leer(request: &Request) -> laravel::Result<Self> {
        Ok(Self {
            input: request.parse()?,
            malos: Vec::new(),
        })
    }

    /// `required|string|max:…`
    pub(crate) fn texto(&mut self, campo: &'static str, max: usize) -> String {
        // Como PHP, `required` rechaza también los espacios solos: la contraseña llega sin recortar.
        let vacio = match self.valor(campo) {
            Value::Null => true,
            Value::String(texto) => texto.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']).is_empty(),
            _ => false,
        };
        if vacio {
            self.malos.push(campo);
            return String::new();
        }

        self.opcional(campo, max).unwrap_or_default()
    }

    /// `nullable|string|max:…`
    pub(crate) fn opcional(&mut self, campo: &'static str, max: usize) -> Option<String> {
        match self.valor(campo) {
            Value::Null => None,
            Value::String(texto) if texto.chars().count() <= max => Some(texto.clone()),
            _ => {
                self.malos.push(campo);
                None
            }
        }
    }

    /// `required|boolean`: PHP solo admite `true`, `false`, `1`, `0`, `"1"` y `"0"`.
    pub(crate) fn booleano(&mut self, campo: &'static str) -> bool {
        let valor = match self.valor(campo) {
            Value::Bool(b) => Some(*b),
            Value::Number(n) => n.as_i64().filter(|n| matches!(n, 0 | 1)).map(|n| n == 1),
            Value::String(s) if s == "0" || s == "1" => Some(s == "1"),
            _ => None,
        };
        if valor.is_none() {
            self.malos.push(campo);
        }

        valor.unwrap_or_default()
    }

    pub(crate) fn exigir(&self) -> laravel::Result<()> {
        let campos = self.malos.join(", ");

        abortar_si(
            !self.malos.is_empty(),
            422,
            format!("Revise estos datos y vuelva a intentar: {campos}."),
        )
    }

    fn valor(&self, campo: &str) -> &Value {
        &self.input[campo]
    }
}

pub async fn store(request: Request) -> laravel::Result<Response> {
    let mut campos = Campos::leer(&request)?;
    let machine_id = campos.texto("machine_id", 255);
    let host_name = campos.texto("host_name", 120);
    let os = campos.texto("os", 120);
    let tool = campos.texto("tool", 120);
    let profile = campos.opcional("profile", 2000);
    campos.exigir()?;
    let device_code = secreto();
    let device_code_hash = huella(&device_code);

    let user_code = db::transaction(async |_| {
        LoginRequest::query()
            .filter(LoginRequest::expires_at.lt(fecha::ahora()))
            .delete()
            .await?;
        let user_code = loop {
            let code = format!("{}-{}", letters(), letters());
            if LoginRequest::query()
                .filter(LoginRequest::user_code.eq(code.clone()))
                .first()
                .await?
                .is_none()
            {
                break code;
            }
        };
        create!(LoginRequest {
            device_code_hash: device_code_hash.clone(),
            user_code: user_code.clone(),
            machine_id: machine_id.clone(),
            host_name: host_name.clone(),
            os: os.clone(),
            tool: tool.clone(),
            profile: profile.clone(),
            expires_at: fecha::ahora() + MINUTES.minutes(),
        })
        .await?;

        Ok(user_code)
    })
    .await?;

    // Sale de APP_URL, no del pedido.
    let base = laravel::config().app.url.trim_end_matches('/').to_owned();
    let body = json!({
        "device_code": device_code,
        "user_code": user_code,
        "verify_url": format!("{base}/activar?codigo={user_code}"),
        "interval": 3,
        "expires_in": MINUTES * 60,
    });

    Ok((StatusCode::CREATED, Json(body)).into_response())
}

pub async fn token(request: Request) -> laravel::Result<Response> {
    let mut campos = Campos::leer(&request)?;
    let code = campos.texto("device_code", 255);
    campos.exigir()?;
    let hash = huella(&code);

    // La transacción toma el candado al empezar: de dos pedidos a la vez, solo uno ve «approved».
    db::transaction(async |_| {
        let login = LoginRequest::query()
            .filter(LoginRequest::device_code_hash.eq(hash.clone()))
            .first()
            .await?;
        let Some(mut login) = login.filter(|l| !vencido(l.expires_at) && l.status != "delivered") else {
            return Err(aviso(
                410,
                "El código venció o ya se usó. Corra «coord login» otra vez.",
            ));
        };
        abortar_si(login.status == "rejected", 403, "La persona rechazó la conexión.")?;
        if login.status == "pending" {
            let body = json!({ "message": "Falta que la persona apruebe el código." });
            return Ok((StatusCode::ACCEPTED, Json(body)).into_response());
        }

        let host = Host::query()
            .filter(Host::machine_id.eq(login.machine_id.clone()))
            .first()
            .await?;
        let host = match host {
            Some(mut host) => {
                // Sin cambios no escribe: `updated_at` se queda, como en PHP.
                update!(host {
                    name: login.host_name.clone(),
                    os: Some(login.os.clone()),
                    hidden_at: None::<DateTime>
                })
                .await?;
                host
            }
            None => {
                create!(Host {
                    machine_id: login.machine_id.clone(),
                    name: login.host_name.clone(),
                    os: Some(login.os.clone())
                })
                .await?
            }
        };

        let token = secreto();
        let token_hash = huella(&token);
        let credential = Credential::query()
            .filter(Credential::host_id.eq(host.id))
            .filter(Credential::tool.eq(login.tool.clone()))
            .first()
            .await?;
        match credential {
            Some(mut credential) => {
                update!(credential {
                    profile: login.profile.clone(),
                    token_hash: token_hash,
                    last_used_at: None::<DateTime>
                })
                .await?;
            }
            None => {
                create!(Credential {
                    host_id: host.id,
                    tool: login.tool.clone(),
                    profile: login.profile.clone(),
                    token_hash: token_hash
                })
                .await?;
            }
        }
        update!(login {
            status: "delivered".to_owned()
        })
        .await?;

        Ok(Json(json!({ "token": token, "host": host.name, "tool": login.tool })).into_response())
    })
    .await
}

/// El `isPast()` de PHP: compara con la hora con fracción.
pub(crate) fn vencido(expires_at: DateTime) -> bool {
    expires_at < fecha::desde(laravel::now().timestamp())
}

fn secreto() -> String {
    hex(&rand::random::<[u8; 32]>())
}

fn huella(texto: &str) -> String {
    hex(&Sha256::digest(texto))
}

fn letters() -> String {
    (0..4)
        .map(|_| char::from(LETTERS[rand::random_range(0..LETTERS.len())]))
        .collect()
}
