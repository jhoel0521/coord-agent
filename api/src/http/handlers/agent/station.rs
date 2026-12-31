//! Puestos: tomar uno y ver el estado.
use std::collections::HashMap;

use axum::Extension;
use laravel::db::{self, col};
use laravel::http::{IntoResponse, Json, Request, Response, StatusCode};
use laravel::model::{create, update};
use serde::Serialize;
use serde_json::{Value, json};

use crate::coord::aviso::{abortar_si, aviso};
use crate::coord::events::{self, Inbox};
use crate::coord::reglas::PhpBool;
use crate::coord::stations::{self, Answer, HostSample, MAX_STATIONS, Schedule, Who};
use crate::coord::{fecha, leases, solo};
use crate::http::middleware::agent::Agent;
use crate::models::{Card, Credential, Host, Lease, Station};

// El orden de los campos es el del mensaje «Revise estos datos…».
#[laravel::input]
#[validate(anyone)]
pub struct Start {
    #[validate(required)]
    who: Who,
    #[validate(required)]
    host: HostSample,
    #[validate(required, max_length(120))]
    project: String,
    #[validate(max_length(120))]
    goal: Option<String>,
    #[validate(max_length(2000))]
    provider: Option<String>,
    #[validate(max_length(2000))]
    model: Option<String>,
    #[validate(max_length(2000))]
    profile: Option<String>,
    #[validate(max_length(2000))]
    branch: Option<String>,
    #[validate(required, PhpBool)]
    take: bool,
}

#[derive(Serialize)]
struct Started {
    station: Value,
    #[serde(flatten)]
    schedule: Schedule,
    answers: Vec<Answer>,
    inbox: Vec<Inbox>,
}

pub async fn start(Extension(agent): Extension<Agent>, mut request: Request) -> laravel::Result<Response> {
    request.transform_input(|input| {
        stations::complete_who(input);
        stations::host_input(input);
    });
    let data: Start = request.validate().await?;

    // La transacción bloquea la escritura desde el principio: dos `start` a la vez no duplican.
    db::transaction(async |_| take(&agent.credential, &data).await).await
}

async fn take(credential: &Credential, data: &Start) -> laravel::Result<Response> {
    let who = &data.who;
    let existing = Station::query()
        .filter(Station::host_id.eq(credential.host_id))
        .filter(Station::root.eq(&who.root))
        .filter(Station::section.eq(&who.section))
        .first()
        .await?;
    let same = existing.as_ref().is_some_and(|s| s.session == who.session);
    // Uno archivado no lo ocupa nadie, pero al volver cuenta otra vez en el tope.
    let archived = existing.as_ref().is_some_and(|s| s.archived_at.is_some());

    // El servidor no juzga si la otra sesión sigue viva: eso lo decide coord en la PC.
    match &existing {
        Some(station) if !same && !archived && !data.take => {
            let body = json!({
                "message": "Otra sesión ocupa este puesto. Elija otra sección.",
                "occupant": solo(station, &["session", "tool", "seen_at"]),
            });

            return Ok((StatusCode::CONFLICT, Json(body)).into_response());
        }
        Some(_) if !archived => {}
        _ => abortar_si(
            Station::query()
                .filter(Station::host_id.eq(credential.host_id))
                .filter(Station::archived_at.is_null())
                .count()
                .await?
                >= MAX_STATIONS,
            422,
            format!(
                "Esta PC ya tiene {MAX_STATIONS} puestos. Retome una sección que ya exista o pida a la persona que quite en el tablero las que no se usan."
            ),
        )?,
    }

    let goal = data.goal.clone().or_else(|| existing.as_ref().map(|s| s.goal.clone()));
    let Some(goal) = goal.filter(|g| !g.is_empty()) else {
        return Err(aviso(
            422,
            format!(
                "Falta el objetivo de este puesto. Agréguelo así: coord start --section {} --goal \"…\"",
                who.section
            ),
        ));
    };

    // La misma sesión que repite start sin un dato lo conserva.
    let kept = existing.as_ref().filter(|_| same);
    let provider = data.provider.clone().or_else(|| kept.and_then(|s| s.provider.clone()));
    let model = data.model.clone().or_else(|| kept.and_then(|s| s.model.clone()));
    let profile = data
        .profile
        .clone()
        .or_else(|| kept.and_then(|s| s.profile.clone()))
        .or_else(|| credential.profile.clone());
    let branch = data.branch.clone().or_else(|| kept.and_then(|s| s.branch.clone()));

    let id = match existing {
        Some(mut station) => {
            update!(station {
                project: data.project.clone(),
                goal: goal,
                tool: credential.tool.clone(),
                provider: provider,
                model: model,
                profile: profile,
                branch: branch,
                session: who.session.clone(),
                seen_at: fecha::ahora(),
                archived_at: None,
            })
            .await?;
            station.id
        }
        None => {
            create!(Station {
                host_id: credential.host_id,
                root: who.root.clone(),
                section: who.section.clone(),
                project: data.project.clone(),
                goal: goal,
                tool: credential.tool.clone(),
                provider: provider,
                model: model,
                profile: profile,
                branch: branch,
                session: who.session.clone(),
                seen_at: fecha::ahora(),
            })
            .await?
            .id
        }
    };
    let mut host = Host::find_or_fail(credential.host_id).await?;
    stations::update_host(&mut host, &data.host).await?;

    // Releído: los valores por defecto los pone la base.
    let station = Station::find_or_fail(id).await?;
    let body = Started {
        station: solo(
            &station,
            &[
                "id",
                "project",
                "root",
                "section",
                "tool",
                "goal",
                "status",
                "note",
                "done",
                "total",
                "reported_at",
                "seen_at",
            ],
        ),
        schedule: stations::schedule(fecha::ahora()).await?,
        answers: stations::answers(&station).await?,
        inbox: events::inbox(station.id).await?,
    };

    Ok(Json(body).into_response())
}

#[derive(Serialize)]
struct Status<'a> {
    #[serde(serialize_with = "fecha::ser")]
    now: laravel::time::civil::DateTime,
    #[serde(flatten)]
    schedule: Schedule,
    host: Value,
    leases: Vec<LeaseView<'a>>,
    stations: Vec<Neighbour>,
}

#[derive(Serialize)]
struct LeaseView<'a> {
    #[serde(flatten)]
    row: Value,
    #[serde(flatten)]
    timing: leases::Timing,
    advanced_by: Option<&'a str>,
}

#[derive(Serialize)]
struct Neighbour {
    project: String,
    host: String,
    here: bool,
    root: String,
    section: String,
    goal: String,
    doing: Vec<String>,
    tool: String,
    #[serde(serialize_with = "fecha::ser_opt")]
    seen_at: Option<laravel::time::civil::DateTime>,
}

pub async fn status(Extension(agent): Extension<Agent>, _request: Request) -> laravel::Result<Response> {
    let host = agent.host;
    let durations = leases::Durations::load(Some(host.id)).await?;
    let rows = Lease::query()
        .filter(Lease::host_id.eq(host.id))
        .filter(Lease::status.is_in(["queued", "running"]))
        .order_by(Lease::id)
        .get()
        .await?;
    let fields = [
        "id",
        "station_id",
        "sub",
        "label",
        "ram_mb",
        "cpu",
        "heavy",
        "status",
        "reason",
        "position",
        "used_mb",
        "queued_at",
        "started_at",
    ];
    let body = Status {
        // PHP manda aquí los microsegundos.
        now: fecha::ahora_us(),
        schedule: stations::schedule(fecha::ahora()).await?,
        host: solo(
            &host,
            &[
                "id",
                "name",
                "os",
                "ram_total_mb",
                "ram_free_mb",
                "cpu_threads",
                "cpu_pct",
                "temp_c",
                "margin_mb",
                "max_temp",
                "seen_at",
            ],
        ),
        leases: rows
            .iter()
            .map(|lease| LeaseView {
                row: solo(lease, &fields),
                timing: durations.timing(lease.id, &lease.status, lease.started_at),
                advanced_by: leases::advanced_by(lease.advanced_by.as_deref()),
            })
            .collect(),
        stations: neighbours(host.id).await?,
    };

    Ok(Json(body).into_response())
}

/// Los puestos de la PC y los de sus mismos proyectos en otras, para que nadie tome la tarea de otro.
async fn neighbours(host_id: i64) -> laravel::Result<Vec<Neighbour>> {
    let projects = db::table("stations")
        .select(["project"])
        .filter(col("host_id").eq(host_id))
        .filter(col("archived_at").is_null());
    let stations = Station::query()
        .filter(Station::host_id.eq(host_id) | (Station::project.is_in(projects) & Station::status.ne("done")))
        .filter(Station::archived_at.is_null())
        .order_by(Station::project)
        .order_by(Station::section)
        .order_by(Station::id)
        .get()
        .await?;

    let hosts: HashMap<i64, String> = Host::query()
        .filter(Host::id.is_in(stations.iter().map(|s| s.host_id).collect::<Vec<_>>()))
        .get()
        .await?
        .into_iter()
        .map(|h| (h.id, h.name))
        .collect();
    let cards = Card::query()
        .filter(Card::station_id.is_in(stations.iter().map(|s| s.id).collect::<Vec<_>>()))
        .filter(Card::col.eq("doing"))
        .filter(Card::dropped.eq(false))
        .order_by(Card::position)
        .get()
        .await?;
    let mut doing: HashMap<i64, Vec<String>> = HashMap::new();
    for card in cards {
        doing.entry(card.station_id).or_default().push(card.title);
    }

    Ok(stations
        .into_iter()
        .map(|s| Neighbour {
            project: s.project,
            host: hosts.get(&s.host_id).cloned().unwrap_or_default(),
            here: s.host_id == host_id,
            root: s.root,
            section: s.section,
            goal: s.goal,
            doing: doing.remove(&s.id).unwrap_or_default(),
            tool: s.tool,
            seen_at: s.seen_at,
        })
        .collect())
}
