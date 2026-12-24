//! PCs, credenciales y puestos.
use laravel::db;
use laravel::model::update;
use laravel::prelude::{IntoResponse, Json, Request, Response};
use laravel::routing::Params;
use laravel::validation::Sometimes;
use serde_json::json;

use crate::coord::{leases, stations};
use crate::models::{Credential, Host, Station};

#[laravel::input(fills = Host)]
#[validate(anyone)]
struct Limites {
    #[validate(required, between(0, 1048576))]
    margin_mb: Sometimes<i64>,
    #[validate(required, between(25, 115))]
    max_temp: Sometimes<i64>,
}

fn hecho() -> Response {
    Json(json!({ "ok": true }))
        .into_response()
        .with_header("cache-control", "no-cache, private")
}

pub async fn update(Params(id): Params<i64>, request: Request) -> laravel::Result<Response> {
    // Como en PHP, primero se valida (422) y después se busca la PC (404).
    let limites = request.validate::<Limites>().await?;
    let mut host = Host::find_or_fail(id).await?;
    update!(host { ..limites }).await?;

    Ok(hecho())
}

pub async fn destroy_credential(Params(id): Params<i64>) -> laravel::Result<Response> {
    db::transaction(async |_| {
        let credential = Credential::find_or_fail(id).await?;
        let host = Host::find_or_fail(credential.host_id).await?;
        // Los puestos quedan para que otra herramienta los retome; sus reservas, no.
        let puestos = Station::query()
            .filter(Station::host_id.eq(host.id))
            .filter(Station::tool.eq(credential.tool.as_str()))
            .get()
            .await?;
        for puesto in &puestos {
            leases::release_station(puesto).await?;
        }
        credential.delete().await?;
        stations::remove_host_if_unused(&host).await
    })
    .await?;

    Ok(hecho())
}

pub async fn destroy_station(Params(id): Params<i64>) -> laravel::Result<Response> {
    db::transaction(async |_| {
        let station = Station::find_or_fail(id).await?;
        let host = Host::find_or_fail(station.host_id).await?;
        leases::release_station(&station).await?;
        station.delete().await?;
        stations::remove_host_if_unused(&host).await
    })
    .await?;

    Ok(hecho())
}
