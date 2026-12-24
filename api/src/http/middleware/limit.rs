//! Límites por ventana fija, como los de PHP (el `Throttle` del framework repone de a poco).
use std::collections::HashMap;
use std::sync::Mutex;

use laravel::container::Inject;
use laravel::http::{Next, Request, Response, middleware};

use crate::coord::aviso::aviso;

/// Cuántas veces se usó cada clave y cuándo (segundo Unix) vuelve a cero.
#[derive(Default)]
pub struct Intentos(Mutex<HashMap<String, (u32, i64)>>);

impl Intentos {
    /// Segundos que faltan si `key` ya llegó a `max`.
    pub fn blocked(&self, key: &str, max: u32) -> Option<i64> {
        let now = laravel::now().timestamp().as_second();
        let map = self.0.lock().expect("el candado de intentos");

        map.get(key)
            .filter(|(hits, until)| *hits >= max && *until > now)
            .map(|(_, until)| until - now)
    }

    /// Cuenta un uso en la ventana de `seconds` y devuelve cuántos van.
    pub fn hit(&self, key: &str, seconds: i64) -> u32 {
        let now = laravel::now().timestamp().as_second();
        let mut map = self.0.lock().expect("el candado de intentos");
        if map.len() > 1000 {
            map.retain(|_, (_, until)| *until > now);
        }
        let entry = map.entry(key.to_owned()).or_insert((0, now + seconds));
        if entry.1 <= now {
            *entry = (0, now + seconds);
        }
        entry.0 = entry.0.saturating_add(1);

        entry.0
    }
}

/// El 429 con su `Retry-After`.
pub(crate) fn too_many(seconds: i64) -> laravel::Error {
    aviso(429, "Demasiados intentos. Espere un minuto y vuelva a probar.")
        .with_header("retry-after", seconds.to_string())
}

/// `max` pedidos por minuto e IP, con un contador por `bucket`.
#[middleware]
pub async fn limit(
    intentos: Inject<Intentos>,
    request: Request,
    next: Next,
    bucket: &'static str,
    max: u32,
) -> laravel::Result<Response> {
    // En IPv6 cada cliente tiene una red /64 entera para cambiar de dirección.
    let key = format!("{bucket}:{}", request.ip_network());
    if let Some(seconds) = intentos.blocked(&key, max) {
        return Err(too_many(seconds)
            .with_header("x-ratelimit-limit", max.to_string())
            .with_header("x-ratelimit-remaining", "0"));
    }
    let left = max.saturating_sub(intentos.hit(&key, 60));
    let response = next.run(request).await;

    Ok(response
        .with_header("x-ratelimit-limit", max.to_string())
        .with_header("x-ratelimit-remaining", left.to_string()))
}
