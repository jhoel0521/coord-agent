//! El monitor de una PC: informa su estado sin que haya agentes.
use axum::Extension;
use laravel::container::Inject;
use laravel::db::{self, Json as Columna};
use laravel::model::update;
use laravel::prelude::{IntoResponse, Json, Request, Response};
use serde_json::json;

use crate::coord::aviso::{abortar_si, aviso};
use crate::coord::fecha;
use crate::coord::presencia::Presencia;
use crate::coord::stations::{self, HostSample, MONITOR};
use crate::http::middleware::agent::Agent;
use crate::models::{Credential, Host, Programa};

#[laravel::input]
#[validate(anyone)]
struct Informe {
    host: Option<HostSample>,
    #[validate(max_items(40))]
    tasks: Option<Vec<Programa>>,
}

/// Lo que `host` trae solo del monitor: sin dato, se borra el anterior.
#[laravel::input(fills = Host)]
#[derive(Clone)]
struct Disco {
    #[validate(between(0, 100000000))]
    disk_free_mb: Option<i64>,
    #[validate(between(0.0, 100.0))]
    disk_busy_pct: Option<f64>,
}

#[laravel::input]
#[validate(anyone)]
struct ConDisco {
    host: Option<Disco>,
}

fn solo_monitor(agent: &Agent) -> laravel::Result<()> {
    abortar_si(
        agent.credential.tool != MONITOR,
        403,
        "Solo el monitor de la PC puede hacer esto.",
    )
}

/// Sin `host` ni `tasks` solo pregunta si alguien mira la PC.
pub async fn store(
    Extension(agent): Extension<Agent>,
    presencia: Inject<Presencia>,
    mut request: Request,
) -> laravel::Result<Response> {
    solo_monitor(&agent)?;
    request.transform_input(stations::host_input);
    let informe: Informe = request.validate().await?;
    let ConDisco { host: disco } = request.validate().await?;

    match (informe.host, disco, informe.tasks) {
        (Some(sample), Some(disco), Some(tasks)) => {
            db::transaction(async |_| {
                let mut host = Host::find_or_fail(agent.credential.host_id).await?;
                stations::update_host(&mut host, &sample).await?;
                update!(host {
                    tasks: Some(Columna(tasks.clone())),
                    tasks_at: Some(fecha::ahora()),
                    ..disco.clone()
                })
                .await?;

                Ok(())
            })
            .await?;
        }
        (None, _, None) => {}
        (host, ..) => {
            let falta = if host.is_none() { "host" } else { "tasks" };
            return Err(aviso(422, format!("Revise estos datos y vuelva a intentar: {falta}.")));
        }
    }

    Ok(Json(json!({ "live": presencia.hosts.active(agent.credential.host_id) })).into_response())
}

pub async fn remove(Extension(agent): Extension<Agent>) -> laravel::Result<Response> {
    solo_monitor(&agent)?;
    db::transaction(async |_| {
        // Otra baja pudo llegar primero.
        match Credential::find(agent.credential.id).await? {
            Some(credential) => stations::revoke(credential).await,
            None => Ok(()),
        }
    })
    .await?;

    Ok(Json(json!({ "removed": true })).into_response())
}
