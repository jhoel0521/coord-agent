//! PCs, credenciales y puestos.
use laravel::container::Inject;
use laravel::db;
use laravel::model::update;
use laravel::prelude::{IntoResponse, Json, Request, Response};
use laravel::routing::Params;
use laravel::time::ToSpan;
use laravel::time::civil::DateTime;
use laravel::validation::Sometimes;
use serde::Serialize;
use serde_json::json;

use crate::coord::presencia::Presencia;
use crate::coord::stations::MONITOR;
use crate::coord::{fecha, leases, stations};
use crate::models::{Credential, Host, Programa, Station, ser_numero};

#[laravel::input(fills = Host)]
#[validate(anyone)]
struct Limites {
    #[validate(required, between(0, 1048576))]
    margin_mb: Sometimes<i64>,
    #[validate(required, between(25, 115))]
    max_temp: Sometimes<i64>,
}

/// Lo que ve la persona de una PC: `machine_id` no sale.
#[derive(Serialize)]
struct Detalle {
    id: i64,
    name: String,
    os: Option<String>,
    ram_total_mb: Option<i64>,
    ram_free_mb: Option<i64>,
    cpu_threads: Option<i64>,
    #[serde(serialize_with = "ser_numero")]
    cpu_pct: Option<f64>,
    #[serde(serialize_with = "ser_numero")]
    temp_c: Option<f64>,
    #[serde(serialize_with = "fecha::ser_opt")]
    seen_at: Option<DateTime>,
    monitor: bool,
    #[serde(serialize_with = "fecha::ser_opt")]
    tasks_at: Option<DateTime>,
    disk_free_mb: Option<i64>,
    #[serde(serialize_with = "ser_numero")]
    disk_busy_pct: Option<f64>,
    tasks: Vec<Programa>,
}

fn hecho() -> Response {
    Json(json!({ "ok": true }))
        .into_response()
        .with_header("cache-control", "no-cache, private")
}

/// El detalle de una PC. Pedirlo le avisa al monitor que alguien mira.
pub async fn show(presencia: Inject<Presencia>, Params(id): Params<i64>) -> laravel::Result<Response> {
    let host = Host::query().filter(Host::hidden_at.is_null()).find_or_fail(id).await?;
    presencia.hosts.mark(host.id);
    let monitor = Credential::query()
        .filter(Credential::host_id.eq(host.id))
        .filter(Credential::tool.eq(MONITOR))
        .exists()
        .await?;
    // Lo viejo no se muestra como actual; `tasks_at` queda para decir desde cuándo.
    let fresh = host.tasks_at.is_some_and(|at| at >= fecha::ahora() - 10.minutes());

    Ok(Json(Detalle {
        id: host.id,
        name: host.name,
        os: host.os,
        ram_total_mb: host.ram_total_mb,
        ram_free_mb: host.ram_free_mb,
        cpu_threads: host.cpu_threads,
        cpu_pct: host.cpu_pct,
        temp_c: host.temp_c,
        seen_at: host.seen_at,
        monitor,
        tasks_at: host.tasks_at,
        disk_free_mb: host.disk_free_mb.filter(|_| fresh),
        disk_busy_pct: host.disk_busy_pct.filter(|_| fresh),
        tasks: host.tasks.filter(|_| fresh).map(|tasks| tasks.0).unwrap_or_default(),
    })
    .into_response())
}

pub async fn update(Params(id): Params<i64>, request: Request) -> laravel::Result<Response> {
    // Como en PHP, primero se valida (422) y después se busca la PC (404).
    let limites = request.validate::<Limites>().await?;
    let mut host = Host::query().filter(Host::hidden_at.is_null()).find_or_fail(id).await?;
    update!(host { ..limites }).await?;

    Ok(hecho())
}

pub async fn destroy_credential(Params(id): Params<i64>) -> laravel::Result<Response> {
    db::transaction(async |_| stations::revoke(Credential::find_or_fail(id).await?).await).await?;

    Ok(hecho())
}

/// Lo saca del tablero y conserva su chat.
pub async fn destroy_station(Params(id): Params<i64>) -> laravel::Result<Response> {
    db::transaction(async |_| {
        let mut station = Station::query()
            .filter(Station::archived_at.is_null())
            .find_or_fail(id)
            .await?;
        let host = Host::find_or_fail(station.host_id).await?;
        leases::release_station(&station).await?;
        update!(station {
            archived_at: fecha::ahora()
        })
        .await?;
        stations::remove_host_if_unused(&host).await
    })
    .await?;

    Ok(hecho())
}
