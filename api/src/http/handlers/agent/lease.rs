//! Reservas de RAM. Pedir, latir y terminar van cada uno en una transacción: entre leer el cupo y
//! guardar no entra otro.
use axum::Extension;
use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::{IntoResponse, Json, Request, Response};
use laravel::routing::Params;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::config::coord::Coord;
use crate::coord::aviso::{abortar_si, aviso};
use crate::coord::events::{self, New};
use crate::coord::stations::{self, Who};
use crate::coord::{fecha, leases, notifier};
use crate::http::handlers::agent::decision::ConQuien;
use crate::http::middleware::agent::Agent;
use crate::models::{Card, Host, Lease, Station};

/// En marcha y en cola, por PC: el tablero las muestra todas.
const MAX_ACTIVE: u64 = 100;
const MAX_MB: i64 = 100_000_000;

/// Valida el cuerpo como las reglas de PHP y junta, en su orden, los campos que fallan.
struct Revision<'a> {
    body: &'a Value,
    fallan: Vec<&'static str>,
}

impl<'a> Revision<'a> {
    fn new(body: &'a Value) -> Self {
        Self {
            body,
            fallan: Vec::new(),
        }
    }

    fn campo<T>(&mut self, path: &'static str, required: bool, leer: impl FnOnce(&'a Value) -> Option<T>) -> Option<T> {
        let valor = path
            .split('.')
            .try_fold(self.body, |v, key| v.get(key))
            .filter(|v| !v.is_null());
        let leido = valor.and_then(leer);
        if leido.is_none() && (required || valor.is_some()) {
            self.fallan.push(path);
        }

        leido
    }

    fn texto(&mut self, path: &'static str, required: bool, max: usize) -> Option<String> {
        self.campo(path, required, |v| {
            v.as_str().filter(|s| s.chars().count() <= max).map(str::to_owned)
        })
    }

    /// Como `integer` de PHP (`filter_var`): admite `5.0`, `"5"` y `true`, que vale 1; no `"05"`.
    fn entero(&mut self, path: &'static str, required: bool, min: i64, max: i64) -> Option<i64> {
        self.campo(path, required, |v| {
            let n = match v {
                Value::Bool(true) => Some(1),
                Value::String(s) => {
                    let digitos = s.strip_prefix(['+', '-']).unwrap_or(s);
                    s.parse().ok().filter(|_| digitos == "0" || !digitos.starts_with('0'))
                }
                _ => v
                    .as_i64()
                    .or_else(|| v.as_f64().filter(|f| f.fract() == 0.0).map(|f| f as i64)),
            };
            n.filter(|n| (min..=max).contains(n))
        })
    }

    /// Como el `boolean` de PHP: `true`, `false`, `1`, `0`, `"1"` y `"0"`.
    fn booleano(&mut self, path: &'static str) -> Option<bool> {
        self.campo(path, false, |v| match v {
            Value::Bool(b) => Some(*b),
            Value::Number(n) => n.as_u64().filter(|n| *n <= 1).map(|n| n == 1),
            Value::String(s) if s == "0" || s == "1" => Some(s == "1"),
            _ => None,
        })
    }

    fn numero(&mut self, path: &'static str, min: f64, max: f64) -> Option<f64> {
        self.campo(path, false, |v| {
            let n = match v {
                Value::String(s) => s.parse().ok(),
                _ => v.as_f64(),
            };
            n.filter(|n| (min..=max).contains(n))
        })
    }

    fn muestra(&mut self) -> Muestra {
        self.campo("host", true, |v| {
            let lleno = v.as_object().is_some_and(|o| !o.is_empty()) || v.as_array().is_some_and(|a| !a.is_empty());
            lleno.then_some(())
        });

        Muestra {
            os: self.texto("host.os", false, 120),
            ram_total_mb: self.entero("host.ram_total_mb", true, 1, MAX_MB).unwrap_or_default(),
            ram_free_mb: self.entero("host.ram_free_mb", true, 0, MAX_MB).unwrap_or_default(),
            cpu_threads: self.entero("host.cpu_threads", true, 1, 100_000).unwrap_or_default(),
            cpu_pct: self.numero("host.cpu_pct", 0.0, 100.0),
            temp_c: self.numero("host.temp_c", -50.0, 150.0),
        }
    }

    fn fin(self) -> laravel::Result<()> {
        abortar_si(
            !self.fallan.is_empty(),
            422,
            format!("Revise estos datos y vuelva a intentar: {}.", self.fallan.join(", ")),
        )
    }
}

struct Muestra {
    os: Option<String>,
    ram_total_mb: i64,
    ram_free_mb: i64,
    cpu_threads: i64,
    cpu_pct: Option<f64>,
    temp_c: Option<f64>,
}

pub async fn store(Extension(agent): Extension<Agent>, request: Request) -> laravel::Result<Response> {
    let body: Value = request.json()?;
    let mut r = Revision::new(&body);
    let sub = r.texto("sub", false, 120);
    let label = r.texto("label", true, 120).unwrap_or_default();
    let ram_mb = r.entero("ram_mb", true, 1, MAX_MB).unwrap_or_default();
    let cpu = r.entero("cpu", true, 1, 100_000).unwrap_or_default();
    let command_key = r.campo("command_key", false, |v| {
        v.as_str()
            .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(str::to_owned)
    });
    let next = r.booleano("next") == Some(true);
    let muestra = r.muestra();
    r.fin()?;

    let lease = db::transaction(async |_| {
        let mut r = Revision::new(&body);
        let root = r.texto("who.root", true, 2000).unwrap_or_default();
        let section = r.texto("who.section", true, 120).unwrap_or_default();
        let session = r.texto("who.session", true, 255).unwrap_or_default();
        r.fin()?;
        let station = stations::resolve(&agent.credential, &Who { root, section, session }).await?;
        let host = update_host(&agent, &muestra).await?;

        let most = (muestra.ram_total_mb - host.margin_mb).max(0);
        if ram_mb > most {
            return Err(aviso(
                422,
                format!(
                    "Esta PC nunca podrá dar tanta RAM: pide {} GB y como máximo hay {} GB. Pida menos.",
                    leases::gb(ram_mb),
                    leases::gb(most),
                ),
            ));
        }
        let threads = muestra.cpu_threads;
        abortar_si(
            cpu > threads,
            422,
            format!("Esta PC tiene {threads} hilos de CPU y pide {cpu}. Pida menos."),
        )?;
        abortar_si(
            active(host.id).await? >= MAX_ACTIVE,
            422,
            format!("Esta PC ya tiene {MAX_ACTIVE} pruebas en marcha o en cola. Espere a que terminen."),
        )?;

        let ttl = laravel::config().section::<Coord>().queue_seconds;
        let now = fecha::ahora();
        let mut lease = create!(Lease {
            host_id: host.id,
            station_id: station.id,
            sub: sub.clone(),
            label: label.clone(),
            ram_mb,
            cpu,
            heavy: ram_mb >= 3072 || threads <= cpu * 2,
            ttl_seconds: ttl,
            expires_at: now + ttl.seconds(),
            queued_at: Some(now),
            command_key: command_key.clone(),
            advanced_at: next.then_some(now),
            advanced_by: next.then(|| "agent".to_owned()),
        })
        .await?;
        leases::advance(&host).await?;
        lease.refresh().await?;

        Ok(lease)
    })
    .await?;

    let body = json!({ "id": lease.id, "status": lease.status, "reason": lease.reason, "position": lease.position });

    Ok((laravel::http::StatusCode::CREATED, Json(body)).into_response())
}

pub async fn beat(
    Extension(agent): Extension<Agent>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let body: Value = request.json()?;
    let mut r = Revision::new(&body);
    let used_mb = r.entero("used_mb", false, 0, MAX_MB);
    let muestra = r.muestra();
    r.fin()?;

    let body = db::transaction(async |_| {
        let host = update_host(&agent, &muestra).await?;
        let mut lease = Lease::query()
            .filter(Lease::host_id.eq(host.id))
            .find_or_fail(id)
            .await?;
        let mut kill = false;

        // Un latido tardío la devuelve al estado que tenía, aunque ya corra otra pesada.
        let revive = matches!(lease.status.as_str(), "expired" | "lost") && active(host.id).await? < MAX_ACTIVE;
        let status = match (revive, lease.status.as_str()) {
            (true, "expired") => "running",
            (true, _) => "queued",
            (false, status) => status,
        }
        .to_owned();

        if status == "queued" || status == "running" {
            let config = laravel::config();
            let coord = config.section::<Coord>();
            let ttl = match (revive, status.as_str()) {
                (false, _) => lease.ttl_seconds,
                (true, "running") => coord.lease_seconds,
                (true, _) => coord.queue_seconds,
            };
            let used = used_mb.filter(|_| status == "running");
            let used_now = used.or(lease.used_mb);
            let peak = used.map(|u| u.max(lease.peak_mb.unwrap_or(0))).or(lease.peak_mb);
            let reason = if revive { None } else { lease.reason.clone() };
            let ended_at = if revive { None } else { lease.ended_at };
            let kill_at = if revive { None } else { lease.kill_at };
            let low_reads = if revive { 0 } else { lease.low_reads };
            update!(lease {
                status: status,
                ttl_seconds: ttl,
                reason: reason,
                ended_at: ended_at,
                kill_at: kill_at,
                low_reads: low_reads,
                used_mb: used_now,
                peak_mb: peak,
                expires_at: fecha::ahora() + ttl.seconds(),
            })
            .await?;
            leases::advance(&host).await?;
            lease.refresh().await?;
            kill = lease.status == "running" && leases::should_cut(&host, &mut lease).await?;
        }

        let waiting = Lease::query()
            .filter(Lease::host_id.eq(host.id))
            .filter(Lease::status.eq("queued"))
            .count()
            .await?;

        Ok(json!({
            "status": lease.status,
            "reason": lease.reason,
            "position": lease.position,
            "kill": kill,
            "waiting": waiting,
        }))
    })
    .await?;

    Ok(Json(body).into_response())
}

pub async fn end(
    Extension(agent): Extension<Agent>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let body: Value = request.json()?;
    let mut r = Revision::new(&body);
    let outcome = r.campo("outcome", true, |v| {
        v.as_str().filter(|o| ["finished", "killed", "cancelled"].contains(o))
    });
    let exit_code = r.entero("exit_code", false, -4_294_967_295, 4_294_967_295);
    let peak_mb = r.entero("peak_mb", false, 0, MAX_MB);
    r.fin()?;
    let outcome = outcome.unwrap_or_default();

    let suggested_mb = db::transaction(async |_| {
        let host = Host::find_or_fail(agent.credential.host_id).await?;
        let mut lease = Lease::query().filter(Lease::host_id.eq(host.id)).find_or_fail(id).await?;
        let project = Station::find_or_fail(lease.station_id).await?.project;
        // Repetirlo, o terminar una ya liberada, no cambia nada. Una vencida sí se cierra.
        if matches!(lease.status.as_str(), "finished" | "killed" | "cancelled") {
            return leases::suggestion(&host, &lease, &project).await;
        }

        let peak = peak_mb.unwrap_or(0).max(lease.peak_mb.unwrap_or(0)).max(lease.used_mb.unwrap_or(0));
        let killed = outcome == "killed";
        update!(lease {
            status: outcome.to_owned(),
            exit_code: exit_code,
            peak_mb: Some(peak).filter(|p| *p != 0),
            reason: killed.then(|| "Se cortó porque la PC se quedó casi sin RAM".to_owned()),
            position: None,
            kill_at: None,
            ended_at: Some(fecha::ahora()),
        })
        .await?;
        leases::remember(&lease, &project).await?;

        if killed {
            let key = format!("kill-{}", lease.id);
            let summary = format!(
                "«{}» había reservado {} GB y llegó a usar {} GB. La PC se quedó casi sin RAM. Revise cuánta RAM pide esa prueba.",
                lease.label,
                leases::gb(lease.ram_mb),
                leases::gb(peak),
            );
            let new = New {
                kind: "test_killed",
                author: "system",
                title: Some(lease.label.clone()),
                text: Some(summary.clone()),
                data: Some(json!({ "lease_id": lease.id, "host": host.name })),
                ..New::default()
            };
            let event = events::add(lease.station_id, new).await?;
            Card::update_or_create(
                Card::station_id.eq(lease.station_id) & Card::key.eq(key),
                create!(Card {
                    col: "done",
                    important: true,
                    // No viene de un reporte: cuenta en el tope de las que ya no se reportan.
                    dropped: true,
                    title: "Se cortó una prueba por falta de RAM",
                    summary: Some(summary),
                    event_id: Some(event),
                    ..
                }),
            )
            .await?;
            stations::trim_dropped(host.id).await?;
            // Las demás vuelven a contar de cero: la RAM de la cortada tarda un momento en liberarse.
            update!(Lease::query().filter(Lease::host_id.eq(host.id)).filter(Lease::status.eq("running")) {
                low_reads: 0,
            })
            .await?;
            notifier::test_killed(&lease, event).await?;
        }

        leases::advance(&host).await?;

        leases::suggestion(&host, &lease, &project).await
    })
    .await?;

    Ok(Json(json!({ "ok": true, "suggested_mb": suggested_mb })).into_response())
}

/// Adelanta una prueba propia que espera. Que la persona lo haya pedido lo exige la skill.
pub async fn next(
    Extension(agent): Extension<Agent>,
    Params(id): Params<i64>,
    mut request: Request,
) -> laravel::Result<Response> {
    request.transform_input(stations::complete_who);
    let ConQuien { who }: ConQuien = request.validate().await?;

    let body = db::transaction(async |_| {
        let station = stations::resolve(&agent.credential, &who).await?;
        let lease = Lease::query()
            .filter(Lease::host_id.eq(station.host_id))
            .filter(Lease::id.eq(id))
            .first()
            .await?;
        let Some(lease) = lease else {
            return Err(aviso(404, "Esa prueba no existe en esta PC."));
        };
        abortar_si(lease.station_id != station.id, 403, "Esa prueba es de otro agente.")?;

        leases::go_next(lease, "agent").await
    })
    .await?;

    Ok(Json(body).into_response())
}

async fn active(host_id: i64) -> laravel::Result<u64> {
    Lease::query()
        .filter(Lease::host_id.eq(host_id))
        .filter(Lease::status.is_in(["queued", "running"]))
        .count()
        .await
}

/// La PC se lee dentro de la transacción: la que trae la credencial es de antes del candado.
async fn update_host(agent: &Agent, muestra: &Muestra) -> laravel::Result<Host> {
    let mut host = Host::find_or_fail(agent.credential.host_id).await?;
    let os = muestra.os.clone().or_else(|| host.os.clone());
    update!(host {
        os: os,
        ram_total_mb: Some(muestra.ram_total_mb),
        ram_free_mb: Some(muestra.ram_free_mb),
        cpu_threads: Some(muestra.cpu_threads),
        cpu_pct: muestra.cpu_pct,
        temp_c: muestra.temp_c,
        seen_at: Some(fecha::ahora()),
    })
    .await?;

    Ok(host)
}
