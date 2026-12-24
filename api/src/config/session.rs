//! La sesión de la persona: cookie cifrada, 30 días (`config/session.php`).
use laravel::config::session::Session;
use laravel::config::{self, Env};
use laravel::cookie::SameSite;
use laravel::time::ToSpan;

#[config::section]
fn session(env: &Env) -> Session {
    Session {
        lifetime: (24 * 30).hours().into(),
        expire_on_close: false,
        cookie: "coord_session".into(),
        path: "/".into(),
        domain: None,
        // `None`: solo por HTTPS cuando APP_URL lo es.
        secure: None,
        http_only: true,
        same_site: SameSite::Lax,
        ..Session::from_env(env)
    }
}
