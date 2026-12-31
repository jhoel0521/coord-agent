//! Una tabla, un modelo. Todos los enteros son `i64` para restar sin sorpresas.
mod card;
mod credential;
mod decision;
mod host;
mod lease;
mod login_request;
mod person_session;
mod push_subscription;
mod setting;
mod station;

pub use card::Card;
pub use credential::Credential;
pub use decision::{Decision, Opcion};
pub use host::{Host, Programa};
pub use lease::Lease;
pub use login_request::LoginRequest;
pub use person_session::PersonSession;
pub use push_subscription::PushSubscription;
pub use setting::Setting;
pub use station::Station;

use serde::Serializer;

/// PHP escribe `5` y no `5.0` en el JSON.
pub(crate) fn ser_numero<S: Serializer>(numero: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
    match *numero {
        Some(n) if n.fract() == 0.0 && n.abs() < 1e15 => s.serialize_i64(n as i64),
        Some(n) => s.serialize_f64(n),
        None => s.serialize_none(),
    }
}
