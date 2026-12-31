//! Reparte la RAM y la CPU de cada PC. `advance` y `should_cut` van dentro de una transacción.
use std::cmp::Reverse;
use std::collections::HashMap;

use laravel::db::{self, Condition, FromRow, col, values};
use laravel::model::update;
use laravel::time::ToSpan;
use laravel::time::civil::DateTime;
use serde::Serialize;
use serde_json::{Value, json};

use crate::config::coord::Coord;
use crate::coord::aviso::abortar_si;
use crate::coord::{fecha, settings};
use crate::models::{Host, Lease, Station};

/// Las que todavía se pueden liberar: las vencidas cuentan porque un latido tardío las revive.
pub const RELEASABLE: [&str; 4] = ["queued", "running", "expired", "lost"];

/// Cancela las que cumplan `filtro` y se puedan liberar.
pub async fn cancel(filtro: Condition, reason: &str) -> laravel::Result<()> {
    update!(Lease::query().filter(Lease::status.is_in(RELEASABLE)).filter(filtro) {
        status: "cancelled",
        reason: Some(reason.to_owned()),
        position: None,
        kill_at: None,
        ended_at: Some(fecha::ahora()),
    })
    .await?;

    Ok(())
}

/// Minutos de espera con los que una prueba pasa adelante de todas.
const LONG_WAIT: i64 = 60;

/// Segundos entre los arranques de dos pesadas: dan tiempo a que se vea cuánta CPU usa la primera.
const HEAVY_GAP: i64 = 10;

/// Cuántas corridas de cada comando se guardan, y por cuántos días.
const MAX_STATS: usize = 10;
const STATS_DAYS: i64 = 30;

/// Se llama antes de quitar el puesto.
pub async fn release_station(station: &Station) -> laravel::Result<()> {
    db::transaction(async |_| {
        cancel(Lease::station_id.eq(station.id), "La persona quitó el puesto").await?;
        advance(&Host::find_or_fail(station.host_id).await?).await
    })
    .await
}

/// Vence lo que dejó de dar señales: así un proceso o una PC que se cuelga no bloquea a nadie.
/// Corre en todos los pedidos.
pub async fn sweep() -> laravel::Result<()> {
    let now = fecha::ahora();
    let due = || {
        Lease::query()
            .filter(Lease::status.is_in(["queued", "running"]))
            .filter(Lease::expires_at.lt(now))
    };
    let old = || Lease::query().filter(Lease::ended_at.lt(now - 1.day()));
    let forget = now - STATS_DAYS.days();
    // La de id más bajo es la más vieja: así no se recorre la historia entera en cada pedido.
    let oldest = db::table("test_stats")
        .order_by("id")
        .value::<DateTime>("created_at")
        .await?;

    // Se consulta antes: el tablero pasa por aquí cada 5 s y no debe tomar el candado de escritura.
    if !due().exists().await? && !old().exists().await? && oldest.is_none_or(|at| at >= forget) {
        return Ok(());
    }

    db::transaction(async |_| {
        let mut hosts = due().pluck(Lease::host_id).await?;
        hosts.sort_unstable();
        hosts.dedup();
        update!(due().filter(Lease::status.eq("queued")) {
            status: "lost",
            reason: Some("Dejó de esperar".to_owned()),
            position: None,
            ended_at: Some(now),
        })
        .await?;
        update!(due().filter(Lease::status.eq("running")) {
            status: "expired",
            reason: Some("Dejó de dar señales".to_owned()),
            ended_at: Some(now),
        })
        .await?;
        old().delete().await?;
        db::table("test_stats")
            .filter(col("created_at").lt(forget))
            .delete()
            .await?;
        let hosts: Vec<Host> = Host::find_many(hosts).await?.into_iter().collect();
        advance_all(&hosts).await
    })
    .await
}

/// Las de una PC en ese estado, en orden de llegada.
async fn in_state(host_id: i64, status: &str) -> laravel::Result<Vec<Lease>> {
    Ok(Lease::query()
        .filter(Lease::host_id.eq(host_id))
        .filter(Lease::status.eq(status))
        .order_by(Lease::id)
        .get()
        .await?
        .into_iter()
        .collect())
}

/// Ordena la cola de una PC: las adelantadas, en el orden en que se adelantaron; quien espera
/// `LONG_WAIT` o más, por llegada; después el lugar de su proyecto en la lista de la persona; después
/// la llegada. `places` va por puesto y `last` es el lugar de quien no está en la lista.
fn in_turn(queued: &mut [Lease], places: &HashMap<i64, usize>, last: usize) {
    let limit = fecha::ahora() - LONG_WAIT.minutes();
    queued.sort_by_key(|x| {
        if x.advanced_at.is_some() {
            (0, x.advanced_at, 0, x.id)
        } else if x.queued_at.is_some_and(|at| at <= limit) {
            (1, None, 0, x.id)
        } else {
            (2, None, places.get(&x.station_id).copied().unwrap_or(last), x.id)
        }
    });
}

/// Vuelve a repartir en todas las PCs donde alguien espera.
pub async fn advance_waiting() -> laravel::Result<()> {
    let mut hosts = Lease::query()
        .filter(Lease::status.eq("queued"))
        .pluck(Lease::host_id)
        .await?;
    hosts.sort_unstable();
    hosts.dedup();
    let hosts: Vec<Host> = Host::find_many(hosts).await?.into_iter().collect();

    advance_all(&hosts).await
}

/// Da paso a la cola de una PC.
pub async fn advance(host: &Host) -> laravel::Result<()> {
    advance_all(std::slice::from_ref(host)).await
}

/// Da paso a la cola de cada PC en su orden. Quien no cabe conserva su lugar: lo que pidió queda
/// apartado, así una prueba chica puede adelantarse solo si no le quita nada a la que espera.
/// Todo se lee antes: las consultas no crecen con las PCs ni con la cola.
async fn advance_all(hosts: &[Host]) -> laravel::Result<()> {
    let mut running: HashMap<i64, Vec<Lease>> = HashMap::new();
    let mut queued: HashMap<i64, Vec<Lease>> = HashMap::new();
    let leases = Lease::query()
        .filter(Lease::host_id.is_in(hosts.iter().map(|x| x.id).collect::<Vec<_>>()))
        .filter(Lease::status.is_in(["queued", "running"]))
        .order_by(Lease::id)
        .get()
        .await?;
    for lease in leases {
        let group = if lease.status == "running" {
            &mut running
        } else {
            &mut queued
        };
        group.entry(lease.host_id).or_default().push(lease);
    }

    // Con una sola en espera por PC no hay nada que ordenar.
    let order = if queued.values().any(|x| x.len() > 1) {
        settings::all().await?.project_order
    } else {
        Vec::new()
    };
    let mut places = HashMap::new();
    if !order.is_empty() {
        let ids: Vec<i64> = queued.values().flatten().map(|x| x.station_id).collect();
        for station in Station::find_many(ids).await? {
            if let Some(place) = order.iter().position(|name| *name == station.project) {
                places.insert(station.id, place);
            }
        }
    }

    for host in hosts {
        let mut waiting = queued.remove(&host.id).unwrap_or_default();
        in_turn(&mut waiting, &places, order.len());
        share(host, running.remove(&host.id).unwrap_or_default(), waiting).await?;
    }

    Ok(())
}

/// El reparto de una PC, con la cola ya ordenada.
async fn share(host: &Host, mut running: Vec<Lease>, queued: Vec<Lease>) -> laravel::Result<()> {
    let (mut held_mb, mut held_cpu, mut ahead) = (0, 0, 0);

    for mut lease in queued {
        match blocker(host, &running, &lease, held_mb, held_cpu) {
            None => {
                let ttl = laravel::config().section::<Coord>().lease_seconds;
                let now = fecha::ahora();
                update!(lease {
                    status: "running",
                    started_at: Some(now),
                    reason: None,
                    position: None,
                    ttl_seconds: ttl,
                    expires_at: now + ttl.seconds(),
                })
                .await?;
                running.push(lease);
            }
            Some(why) => {
                ahead += 1;
                held_mb += lease.ram_mb;
                held_cpu += lease.cpu;
                update!(lease {
                    reason: Some(why),
                    position: Some(ahead)
                })
                .await?;
            }
        }
    }

    Ok(())
}

/// Por qué no puede empezar todavía, o `None` si puede.
fn blocker(host: &Host, running: &[Lease], lease: &Lease, held_mb: i64, held_cpu: i64) -> Option<String> {
    // Un `coord` anterior no manda la huella y solo corre una pesada en su PC: darle lugar a otra suya
    // apartaría RAM para nada.
    if lease.heavy
        && lease.command_key.is_none()
        && let Some(heavy) = running.iter().find(|x| x.heavy && x.command_key.is_none())
    {
        return Some(format!("Hay otra prueba pesada en marcha: {}", heavy.label));
    }
    if let Some(temp) = host.temp_c
        && temp >= host.max_temp as f64
    {
        return Some(format!(
            "La PC está caliente: {} °C (límite {} °C)",
            temp.round() as i64,
            host.max_temp
        ));
    }
    if lease.heavy
        && let Some(cpu) = host.cpu_pct
        && cpu >= 90.0
    {
        return Some(format!("La CPU está al {} %", cpu.round() as i64));
    }
    if running.iter().map(|x| x.cpu).sum::<i64>() + held_cpu + lease.cpu > host.cpu_threads.unwrap_or(0) {
        return Some("No quedan hilos de CPU sin reservar".to_owned());
    }
    // Lo que las pruebas en marcha reservaron y todavía no usan ya tiene dueño, aunque figure libre.
    let promised: i64 = running.iter().map(|x| (x.ram_mb - x.used_mb.unwrap_or(0)).max(0)).sum();
    let reserved: i64 = running.iter().map(|x| x.ram_mb).sum();
    let room = (host.ram_free_mb.unwrap_or(0) - promised).min(host.ram_total_mb.unwrap_or(0) - reserved)
        - host.margin_mb
        - held_mb;

    if room < lease.ram_mb {
        return Some(format!(
            "Falta RAM: pide {} GB y hay {} GB para reservar",
            gb(lease.ram_mb),
            gb(room.max(0))
        ));
    }
    let gap = fecha::ahora() - HEAVY_GAP.seconds();

    (lease.heavy
        && running
            .iter()
            .any(|x| x.heavy && x.started_at.is_some_and(|at| at > gap)))
    .then(|| "Dejando arrancar a otra prueba grande".to_owned())
}

fn must_wait(lease: &Lease) -> laravel::Result<()> {
    abortar_si(lease.status != "queued", 409, "Esa prueba ya no está esperando.")
}

/// Pone una prueba que espera delante de todas; `by` es `agent` o `person`. Repetirlo no cambia nada.
/// Como `give_back`, va dentro de una transacción y devuelve cómo quedó.
pub async fn go_next(mut lease: Lease, by: &str) -> laravel::Result<Value> {
    must_wait(&lease)?;
    abortar_si(
        by == "agent" && lease.advanced_by.as_deref() == Some("returned"),
        409,
        "La persona devolvió esa prueba a la cola.",
    )?;
    if lease.advanced_at.is_none() {
        update!(lease {
            advanced_at: Some(fecha::ahora()),
            advanced_by: Some(by.to_owned()),
        })
        .await?;
    }

    settle(lease).await
}

/// La persona devuelve a la cola una prueba adelantada: el agente ya no puede volver a adelantarla.
pub async fn give_back(mut lease: Lease) -> laravel::Result<Value> {
    must_wait(&lease)?;
    if lease.advanced_at.is_some() {
        update!(lease {
            advanced_at: None,
            advanced_by: Some("returned".to_owned()),
        })
        .await?;
    }

    settle(lease).await
}

async fn settle(mut lease: Lease) -> laravel::Result<Value> {
    advance(&Host::find_or_fail(lease.host_id).await?).await?;
    lease.refresh().await?;

    Ok(json!({ "position": lease.position, "status": lease.status }))
}

/// Guarda lo que usó una prueba que terminó bien, si se pudo medir. La lee `suggestion`.
pub async fn remember(lease: &Lease, project: &str) -> laravel::Result<()> {
    let (Some(key), Some(peak), Some(0), "finished") = (
        &lease.command_key,
        lease.peak_mb,
        lease.exit_code,
        lease.status.as_str(),
    ) else {
        return Ok(());
    };
    db::table("test_stats")
        .insert(values! {
            host_id: lease.host_id,
            project: project.to_owned(),
            command_key: key.clone(),
            peak_mb: peak,
            seconds: lease.started_at.map(|at| seconds_between(at, fecha::ahora())),
            created_at: fecha::ahora(),
        })
        .await?;
    let ids = db::table("test_stats")
        .filter(same_command(lease.host_id, project, key))
        .order_by(col("id").desc())
        .pluck::<i64>("id")
        .await?;
    if ids.len() > MAX_STATS {
        db::table("test_stats")
            .filter(col("id").is_in(&ids[MAX_STATS..]))
            .delete()
            .await?;
    }

    Ok(())
}

/// Cuánta RAM conviene pedir la próxima vez: el mayor pico guardado más 50 %, redondeado a medio giga
/// hacia arriba, sin pasar lo que la PC puede dar. `None` sin historia.
pub async fn suggestion(host: &Host, lease: &Lease, project: &str) -> laravel::Result<Option<i64>> {
    let Some(key) = &lease.command_key else {
        return Ok(None);
    };
    let peaks = db::table("test_stats")
        .filter(same_command(host.id, project, key))
        .pluck::<i64>("peak_mb")
        .await?;
    let most = (host.ram_total_mb.unwrap_or(0) - host.margin_mb).max(0);

    Ok(peaks
        .into_iter()
        .max()
        .map(|peak| ((peak * 3 + 1023) / 1024 * 512).min(most))
        .filter(|mb| *mb > 0))
}

fn same_command(host_id: i64, project: &str, key: &str) -> Condition {
    col("host_id").eq(host_id) & col("project").eq(project) & col("command_key").eq(key)
}

fn seconds_between(from: DateTime, to: DateTime) -> i64 {
    to.duration_since(from).as_secs().max(0)
}

/// Cuánto lleva y cuánto le falta a una prueba en marcha. En las demás, todo vacío.
#[derive(Default, Serialize)]
pub struct Timing {
    elapsed_s: Option<i64>,
    remaining_s: Option<i64>,
    /// `ok`, `past`, `slow` o `none`: por qué hay o no hay tiempo.
    estimate: Option<&'static str>,
}

/// Lo que tardaron antes las pruebas en marcha, por reserva.
pub struct Durations(HashMap<i64, Vec<i64>>);

impl Durations {
    /// De una PC, o de todas. Una sola consulta para todas las reservas.
    pub async fn load(host_id: Option<i64>) -> laravel::Result<Self> {
        #[derive(FromRow)]
        struct Row {
            id: i64,
            seconds: i64,
        }

        let mut query = db::table("leases as l")
            .select(["l.id", "t.seconds"])
            .join("stations as s", col("s.id").eq(col("l.station_id")))
            .join(
                "test_stats as t",
                col("t.host_id").eq(col("l.host_id"))
                    & col("t.project").eq(col("s.project"))
                    & col("t.command_key").eq(col("l.command_key")),
            )
            .filter(col("l.status").eq("running"))
            .filter(col("t.seconds").is_not_null());
        if let Some(id) = host_id {
            query = query.filter(col("l.host_id").eq(id));
        }
        let rows: Vec<Row> = query.get().await?;
        let mut all: HashMap<i64, Vec<i64>> = HashMap::new();
        for row in rows {
            all.entry(row.id).or_default().push(row.seconds);
        }
        all.values_mut().for_each(|seconds| seconds.sort_unstable());

        Ok(Self(all))
    }

    pub fn timing(&self, id: i64, status: &str, started_at: Option<DateTime>) -> Timing {
        if status != "running" {
            return Timing::default();
        }
        let elapsed_s = started_at.map(|at| seconds_between(at, fecha::ahora()));
        let past = self.0.get(&id).map(Vec::as_slice).unwrap_or_default();
        let (Some(elapsed), Some(longest)) = (elapsed_s, past.last()) else {
            return Timing {
                elapsed_s,
                remaining_s: None,
                estimate: Some("none"),
            };
        };
        let median = (past[(past.len() - 1) / 2] + past[past.len() / 2]) / 2;
        let estimate = if elapsed < median {
            "ok"
        } else if past.len() >= 3 && elapsed > *longest {
            "slow"
        } else {
            "past"
        };

        Timing {
            elapsed_s,
            remaining_s: (estimate == "ok").then(|| median - elapsed),
            estimate: Some(estimate),
        }
    }
}

/// Quién la adelantó, para mostrar: la que se devolvió a la cola es una más.
pub fn advanced_by(saved: Option<&str>) -> Option<&str> {
    saved.filter(|by| *by != "returned")
}

/// En cada latido de una prueba en marcha: `true` si es la elegida para cortar. Con la PC casi sin RAM
/// en dos latidos seguidos elige una sola.
pub async fn should_cut(host: &Host, lease: &mut Lease) -> laravel::Result<bool> {
    let low = host.ram_free_mb.unwrap_or(0) < laravel::config().section::<Coord>().critical_free_mb;
    let reads = if low { lease.low_reads + 1 } else { 0 };
    update!(lease { low_reads: reads }).await?;

    let now = fecha::ahora();
    let mut running = in_state(host.id, "running").await?;
    let mut chosen = running
        .iter()
        .find(|x| x.kill_at.is_some_and(|at| at > now - 15.seconds()))
        .map(|x| x.id);

    if chosen.is_none() && lease.low_reads >= 2 {
        let used = |x: &Lease| x.used_mb.unwrap_or(0);
        let excess = |x: &Lease| used(x) - x.ram_mb;
        // `min_by_key` se queda con la primera de las empatadas, como el orden estable de PHP.
        let victim = if running.iter().any(|x| excess(x) > 0) {
            running.iter_mut().min_by_key(|x| Reverse(excess(x)))
        } else {
            running.iter_mut().min_by_key(|x| Reverse(used(x)))
        };
        if let Some(victim) = victim {
            update!(victim { kill_at: Some(now) }).await?;
            chosen = Some(victim.id);
        }
    }

    // Si para cuando late la RAM ya volvió, no se corta.
    Ok(low && chosen == Some(lease.id))
}

/// MB como GB con una cifra y coma decimal. Redondea la mitad hacia arriba, como `number_format`.
pub fn gb(mb: i64) -> String {
    let tenths = (mb * 10 + 512) / 1024;

    format!("{},{}", tenths / 10, tenths % 10)
}
