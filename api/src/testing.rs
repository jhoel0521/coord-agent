//! La aplicación de prueba (SQLite en memoria) y los ayudantes de las pruebas de PHP.
use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel::model::create;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::http::middleware::person::open_values;
use crate::models::{Credential, Host, Station};

pub const USUARIO: &str = "persona";
pub const CLAVE: &str = "clave-de-prueba";

pub fn create() -> Application {
    configure().create()
}

/// Para cambiar variables en una prueba: `configure().with_env("COORD_TZ", "America/Lima").create()`.
pub fn configure() -> ApplicationBuilder {
    sin_migrar()
        .with_env("DATABASE_URL", "sqlite::memory:")
        .refresh_database()
}

/// Lo mismo sin preparar la base: para abrir un archivo que ya existe.
pub fn sin_migrar() -> ApplicationBuilder {
    crate::configure().for_testing(env!("CARGO_MANIFEST_DIR")).with_envs([
        ("APP_ENV", "testing"),
        ("APP_DEBUG", "false"),
        ("APP_URL", "https://tablero.example"),
        ("APP_KEY", "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="),
        ("DB_CONNECTION", "sqlite"),
        ("SESSION_DRIVER", "cookie"),
        ("CACHE_STORE", "memory"),
        ("QUEUE_CONNECTION", "sync"),
        ("COORD_TZ", "UTC"),
        ("COORD_ADMIN_USER", USUARIO),
        ("COORD_ADMIN_PASSWORD", CLAVE),
        ("COORD_VAPID_PATH", "storage/app/vapid-de-prueba.json"),
    ])
}

/// Una PC conectada con `claude-code`; su token es `token`.
pub async fn pc(token: &str) -> laravel::Result<Host> {
    let host = create!(Host {
        machine_id: format!("id-{token}"),
        name: format!("PC-{token}")
    })
    .await?;
    credencial(host.id, "claude-code", token).await?;

    Ok(host)
}

/// Conecta otra herramienta a la PC.
pub async fn credencial(host_id: i64, tool: &str, token: &str) -> laravel::Result<Credential> {
    let token_hash: String = Sha256::digest(token).iter().map(|byte| format!("{byte:02x}")).collect();

    create!(Credential {
        host_id,
        tool,
        token_hash
    })
    .await
}

/// Un puesto ya creado, con la sesión `s1` de `who`.
pub async fn puesto(host_id: i64, section: &str) -> laravel::Result<Station> {
    create!(Station {
        host_id,
        root: "/demo-app",
        section,
        project: "demo-app",
        goal: "MVP",
        tool: "claude-code",
        session: "s1",
    })
    .await
}

pub fn who(section: &str) -> Value {
    json!({ "root": "/demo-app", "section": section, "session": "s1" })
}

/// Una muestra de la PC.
pub fn muestra() -> Value {
    json!({ "os": "linux", "ram_total_mb": 64000, "ram_free_mb": 60000, "cpu_threads": 32, "cpu_pct": 5, "temp_c": 40 })
}

/// `POST /api/v1/{path}` como agente; se completa con `.await`.
pub fn agente(app: &Application, path: &str, token: &str, body: Value) -> TestRequest {
    app.post(format!("/api/v1/{path}")).token(token).json(body)
}

/// Lo que va en `.with_session(..)` para ser la persona que entró.
pub async fn sesion() -> laravel::Result<Value> {
    open_values().await
}

/// Los avisos salen después de responder: espera a que terminen antes de contarlos.
pub async fn esperar_avisos(app: &Application) {
    let gateway = app.resolve::<crate::coord::notifier::PushGateway>().await;
    tokio::time::timeout(std::time::Duration::from_secs(10), gateway.idle())
        .await
        .expect("el envío no terminó");
}
