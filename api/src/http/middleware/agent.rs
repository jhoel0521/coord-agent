//! Agentes: la credencial Bearer llega a los manejadores como `Extension<Agent>`.
use laravel::http::{Next, Request, Response, middleware};
use laravel::model::update;
use laravel::time::ToSpan;
use sha2::{Digest, Sha256};

use crate::coord::aviso::aviso;
use crate::coord::fecha;
use crate::models::{Credential, Host};

#[derive(Clone)]
pub struct Agent {
    /// Se leyó antes de cualquier transacción: lo que se escriba se vuelve a leer dentro.
    pub credential: Credential,
    pub host: Host,
}

#[middleware]
pub async fn agent(mut request: Request, next: Next) -> laravel::Result<Response> {
    let credential = match request.bearer_token() {
        Some(token) => {
            let hash = hex(&Sha256::digest(token.as_bytes()));
            Credential::query()
                .filter(Credential::token_hash.eq(hash))
                .first()
                .await?
        }
        None => None,
    };
    let Some(mut credential) = credential else {
        return Err(aviso(
            401,
            "La credencial no sirve o fue revocada. Vuelva a conectar esta PC con «coord login».",
        ));
    };
    let host = Host::find_or_fail(credential.host_id).await?;

    if credential
        .last_used_at
        .is_none_or(|used| used < fecha::ahora() - 1.minute())
    {
        update!(credential {
            last_used_at: fecha::ahora()
        })
        .await?;
    }
    request.extensions_mut().insert(Agent { credential, host });

    Ok(next.run(request).await)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
