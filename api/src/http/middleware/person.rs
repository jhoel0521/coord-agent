//! La persona: la sesión guarda en `person` la huella del usuario y la contraseña vigentes, y en
//! `person_id` un identificador que tiene que seguir en la base. La cookie sola no alcanza.
use hmac::{Hmac, KeyInit, Mac};
use laravel::http::{Next, Request, Response, middleware};
use laravel::model::{create, update};
use laravel::session::Session;
use laravel::time::ToSpan;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use super::agent::hex;
use crate::config::coord::Coord;
use crate::coord::aviso::aviso;
use crate::coord::fecha;
use crate::models::PersonSession;

const UNUSED_DAYS: i64 = 31;

/// `None` si no hay contraseña configurada: entonces nadie entra.
pub fn fingerprint() -> Option<String> {
    let config = laravel::config();
    let coord = config.section::<Coord>();
    let password = coord.admin_password.as_deref().filter(|p| !p.is_empty())?;
    let key = config.app.key.as_deref().unwrap_or_default();
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("HMAC admite claves de cualquier largo");
    mac.update(format!("{}\n{password}", coord.admin_user).as_bytes());

    Some(hex(&mac.finalize().into_bytes()))
}

/// Anota una entrada nueva y devuelve su identificador.
async fn register() -> laravel::Result<String> {
    let id = hex(&rand::random::<[u8; 32]>());
    let now = fecha::ahora();
    PersonSession::query()
        .filter(PersonSession::last_used_at.lt(now - UNUSED_DAYS.days()))
        .delete()
        .await?;
    create!(PersonSession {
        id_hash: hex(&Sha256::digest(&id)),
        last_used_at: now
    })
    .await?;

    Ok(id)
}

/// Lo que la sesión de una persona que entró tiene que guardar.
pub async fn open_values() -> laravel::Result<serde_json::Value> {
    Ok(serde_json::json!({ "person": fingerprint(), "person_id": register().await? }))
}

pub async fn open(session: &Session) -> laravel::Result<()> {
    let id = register().await?;
    session.put("person", fingerprint());
    session.put("person_id", id);

    Ok(())
}

pub async fn close(session: &Session) -> laravel::Result<()> {
    if let Some(id) = session.get::<String>("person_id") {
        PersonSession::query()
            .filter(PersonSession::id_hash.eq(hex(&Sha256::digest(id))))
            .delete()
            .await?;
    }

    Ok(())
}

pub async fn check(session: &Session) -> laravel::Result<bool> {
    let (Some(expected), Some(saved), Some(id)) = (
        fingerprint(),
        session.get::<String>("person"),
        session.get::<String>("person_id"),
    ) else {
        return Ok(false);
    };
    if !bool::from(expected.as_bytes().ct_eq(saved.as_bytes())) {
        return Ok(false);
    }

    let now = fecha::ahora();
    let row = PersonSession::query()
        .filter(PersonSession::id_hash.eq(hex(&Sha256::digest(id))))
        .filter(PersonSession::last_used_at.ge(now - UNUSED_DAYS.days()))
        .first()
        .await?;
    let Some(mut row) = row else {
        return Ok(false);
    };
    // El tablero consulta cada 5 s: se anota como mucho una vez al día.
    if row.last_used_at < now - 1.day() {
        update!(row { last_used_at: now }).await?;
    }

    Ok(true)
}

#[middleware]
pub async fn person(request: Request, next: Next) -> laravel::Result<Response> {
    if !check(request.session()?).await? {
        // Una credencial de agente nunca sirve aquí.
        if request.bearer_token().is_some() {
            return Err(aviso(403, "Solo la persona puede hacer esto."));
        }
        return Err(aviso(401, "Inicie sesión para continuar."));
    }

    Ok(next.run(request).await)
}
