//! El tablero. La web lo pide cada 5 s. Cada estructura enumera lo que PHP selecciona, en su orden, y
//! solo se lee eso: `machine_id`, `session`, `key` y `token_hash` no salen de la base. El JSON se manda
//! por partes: con una PC en sus topes, armarlo entero junto a sus filas no entra en el contenedor.
use std::collections::HashMap;

use laravel::container::Inject;
use laravel::db::{self, FromRow, col};
use laravel::http::{Sender, Streamed};
use laravel::prelude::{IntoResponse, Request, Response};
use laravel::time::{Timestamp, civil::DateTime};
use serde::Serialize;

use crate::config::coord::Coord;
use crate::coord::clock::Mode;
use crate::coord::events::{self, Last};
use crate::coord::leases::{Durations, Timing, advanced_by};
use crate::coord::presencia::Presencia;
use crate::coord::{fecha, settings, stations};
use crate::models::{Decision, Opcion, ser_numero};

/// Lo que va antes de las listas.
#[derive(Serialize)]
struct Cabecera {
    #[serde(serialize_with = "fecha::ser")]
    now: DateTime,
    tz: String,
    #[serde(serialize_with = "fecha::ser_opt")]
    updated_at: Option<DateTime>,
    push_key: Option<serde_json::Value>,
    clock: ClockView,
    settings: SettingsView,
}

#[derive(Serialize)]
struct SettingsView {
    project_order: Vec<String>,
}

#[derive(Serialize)]
struct StationView {
    #[serde(flatten)]
    row: StationRow,
    late: bool,
    /// Si recibe las respuestas al momento.
    listening: bool,
    unread: i64,
    last_event: Option<Last>,
}

#[derive(Serialize)]
struct ClockView {
    quiet: bool,
    mode: &'static str,
    quiet_from: String,
    quiet_to: String,
    #[serde(serialize_with = "fecha::ser")]
    next: DateTime,
}

#[derive(Serialize, FromRow)]
struct StationRow {
    id: i64,
    host_id: i64,
    project: String,
    root: String,
    section: String,
    tool: String,
    provider: Option<String>,
    model: Option<String>,
    profile: Option<String>,
    branch: Option<String>,
    goal: String,
    status: String,
    note: Option<String>,
    done: i64,
    total: i64,
    #[serde(serialize_with = "fecha::ser_opt")]
    reported_at: Option<DateTime>,
}

#[derive(Serialize, FromRow)]
struct CardView {
    id: i64,
    station_id: i64,
    col: String,
    important: bool,
    title: String,
    summary: Option<String>,
    section: Option<String>,
    eta: Option<String>,
    #[serde(rename = "ref")]
    #[db(rename = "ref")]
    referencia: Option<String>,
    #[serde(serialize_with = "fecha::ser_opt")]
    read_at: Option<DateTime>,
    #[serde(serialize_with = "fecha::ser_marca")]
    updated_at: Option<Timestamp>,
    event_id: Option<i64>,
    assigned: bool,
    /// Sale como `killed`: si la puso el servidor por una prueba que cortó `coord`.
    #[serde(rename = "killed", serialize_with = "es_prueba_cortada")]
    key: String,
}

fn es_prueba_cortada<S: serde::Serializer>(key: &str, s: S) -> Result<S::Ok, S::Error> {
    let number = key.strip_prefix("kill-").unwrap_or_default();
    s.serialize_bool(!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
}

#[derive(Serialize, FromRow)]
struct DecisionView {
    id: i64,
    station_id: i64,
    question: String,
    context: Option<String>,
    example: Option<String>,
    #[db(json)]
    options: Vec<Opcion>,
    urgent: bool,
    multiple: bool,
    answer: Option<String>,
    #[serde(serialize_with = "fecha::ser_opt")]
    answered_at: Option<DateTime>,
    result: Option<String>,
    #[serde(serialize_with = "fecha::ser_opt")]
    applied_at: Option<DateTime>,
    #[serde(serialize_with = "fecha::ser_marca_us")]
    created_at: Option<Timestamp>,
    event_id: Option<i64>,
}

#[derive(Serialize, FromRow)]
struct HostRow {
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
    margin_mb: i64,
    max_temp: i64,
    #[serde(serialize_with = "fecha::ser_opt")]
    seen_at: Option<DateTime>,
}

#[derive(Serialize)]
struct HostView<'a> {
    #[serde(flatten)]
    row: HostRow,
    credentials: Vec<&'a CredentialView>,
}

#[derive(Serialize, FromRow)]
struct CredentialView {
    id: i64,
    #[serde(skip)]
    host_id: i64,
    tool: String,
    #[serde(serialize_with = "fecha::ser_opt")]
    last_used_at: Option<DateTime>,
}

#[derive(Serialize)]
struct LeaseView<'a> {
    #[serde(flatten)]
    row: &'a LeaseRow,
    #[serde(flatten)]
    timing: Timing,
    advanced_by: Option<&'a str>,
}

#[derive(Serialize, FromRow)]
struct LeaseRow {
    id: i64,
    host_id: i64,
    station_id: i64,
    sub: Option<String>,
    label: String,
    ram_mb: i64,
    cpu: i64,
    heavy: bool,
    status: String,
    reason: Option<String>,
    position: Option<i64>,
    used_mb: Option<i64>,
    peak_mb: Option<i64>,
    exit_code: Option<i64>,
    #[serde(serialize_with = "fecha::ser_opt")]
    queued_at: Option<DateTime>,
    #[serde(serialize_with = "fecha::ser_opt")]
    started_at: Option<DateTime>,
    #[serde(serialize_with = "fecha::ser_opt")]
    ended_at: Option<DateTime>,
    #[serde(skip)]
    advanced_by: Option<String>,
}

/// La clave pública de los avisos; `null` si no hay archivo o no se entiende.
fn push_key(coord: &Coord) -> Option<serde_json::Value> {
    let claves: serde_json::Value = serde_json::from_slice(&std::fs::read(&coord.vapid_path).ok()?).ok()?;

    claves.get("publicKey").cloned()
}

pub async fn show(presencia: Inject<Presencia>, _request: Request) -> laravel::Result<Response> {
    let now = laravel::now().timestamp();
    let clock = settings::reloj().await?;
    let ajustes = settings::all().await?;
    let config = laravel::config();
    let coord = config.section::<Coord>();
    let updated_at = db::table("stations")
        .filter(col("archived_at").is_null())
        .order_by(col("reported_at").desc())
        .value::<Option<DateTime>>("reported_at")
        .await?
        .flatten();
    let cabecera = Cabecera {
        now: fecha::desde(now),
        tz: coord.tz_name().to_owned(),
        updated_at,
        push_key: push_key(coord),
        clock: ClockView {
            quiet: clock.quiet(now),
            mode: match clock.mode {
                Mode::Auto => "auto",
                Mode::Away => "away",
                Mode::Available => "available",
            },
            quiet_from: ajustes.quiet_from,
            quiet_to: ajustes.quiet_to,
            next: fecha::desde(clock.next(now)),
        },
        settings: SettingsView {
            project_order: ajustes.project_order,
        },
    };
    let mut inicio = serde_json::to_string(&cabecera)?;
    inicio.pop();

    let body = Streamed::channel(move |sender| async move {
        let mut out = Salida {
            sender,
            buffer: inicio,
            first: true,
        };

        out.open("stations");
        let stations: Vec<StationRow> = db::table("stations")
            .select([
                "id",
                "host_id",
                "project",
                "root",
                "section",
                "tool",
                "provider",
                "model",
                "profile",
                "branch",
                "goal",
                "status",
                "note",
                "done",
                "total",
                "reported_at",
            ])
            .filter(col("archived_at").is_null())
            .order_by("project")
            .order_by("section")
            .order_by("id")
            .get()
            .await?;
        let mut ids: Vec<i64> = stations.iter().map(|s| s.id).collect();
        let unread: HashMap<i64, i64> = events::unread(None).await?.into_iter().collect();
        let mut last: HashMap<i64, Last> = events::last(false).await?.into_iter().collect();
        for row in stations {
            let late = clock.late(row.reported_at.map(fecha::instante), &row.status, now);
            let listening = presencia.stations.active(row.id);
            out.row(&StationView {
                late,
                listening,
                unread: unread.get(&row.id).copied().unwrap_or(0),
                last_event: last.remove(&row.id),
                row,
            })
            .await?;
        }
        out.close();

        // Lo leído que terminó o que ya no se reporta no se manda. De a pocos puestos: las tarjetas pesan.
        out.open("cards");
        ids.sort_unstable();
        for stations in ids.chunks(4) {
            let cards: Vec<CardView> = db::table("cards")
                .select([
                    "id",
                    "station_id",
                    "col",
                    "important",
                    "title",
                    "summary",
                    "section",
                    "eta",
                    "ref",
                    "read_at",
                    "updated_at",
                    "event_id",
                    "assigned",
                    "key",
                ])
                .filter(col("station_id").is_in(stations))
                .filter(col("read_at").is_null() | (col("col").ne("done") & col("dropped").eq(false)))
                .order_by("station_id")
                .order_by("position")
                .order_by("id")
                .get()
                .await?;
            for card in &cards {
                out.row(card).await?;
            }
        }
        out.close();

        out.open("decisions");
        let visible = stations::visible_decisions()
            .order_by(Decision::id)
            .pluck(Decision::id)
            .await?;
        for ids in visible.chunks(50) {
            let decisions: Vec<DecisionView> = db::table("decisions")
                .select([
                    "id",
                    "station_id",
                    "question",
                    "context",
                    "example",
                    "options",
                    "urgent",
                    "multiple",
                    "answer",
                    "answered_at",
                    "result",
                    "applied_at",
                    "created_at",
                    "event_id",
                ])
                .filter(col("id").is_in(ids))
                .order_by("id")
                .get()
                .await?;
            for decision in &decisions {
                out.row(decision).await?;
            }
        }
        out.close();

        out.open("messages");
        for message in &events::unread_messages().await? {
            out.row(message).await?;
        }
        out.close();

        out.open("hosts");
        let hosts: Vec<HostRow> = db::table("hosts")
            .select([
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
            ])
            .filter(col("hidden_at").is_null())
            .order_by("name")
            .order_by("id")
            .get()
            .await?;
        // PHP no las ordena: SQLite las entrega por el índice único (host_id, tool).
        let credentials: Vec<CredentialView> = db::table("credentials")
            .select(["id", "host_id", "tool", "last_used_at"])
            .order_by("host_id")
            .order_by("tool")
            .get()
            .await?;
        for row in hosts {
            let own = credentials.iter().filter(|c| c.host_id == row.id).collect();
            out.row(&HostView { row, credentials: own }).await?;
        }
        out.close();

        // Las en marcha y en cola nunca pasan de 100 por PC; de las terminadas, las 100 más nuevas.
        out.open("leases");
        let leases: Vec<LeaseRow> = db::table("leases")
            .select([
                "id",
                "host_id",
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
                "peak_mb",
                "exit_code",
                "queued_at",
                "started_at",
                "ended_at",
                "advanced_by",
            ])
            .filter(db::raw!(
                "id in (select id from (select id, row_number() over \
                 (partition by host_id, status in ('queued', 'running') order by id desc) as n from leases) as t \
                 where n <= 100)"
            ))
            .filter(col("station_id").is_in(stations::active_ids()))
            .order_by("id")
            .get()
            .await?;
        let durations = Durations::load(None).await?;
        for row in &leases {
            out.row(&LeaseView {
                row,
                timing: durations.timing(row.id, &row.status, row.started_at),
                advanced_by: advanced_by(row.advanced_by.as_deref()),
            })
            .await?;
        }
        out.close();

        out.buffer.push('}');
        out.sender.send(out.buffer).await?;

        Ok(())
    })
    .content_type("application/json");

    Ok(body.into_response().with_header("cache-control", "no-cache, private"))
}

/// Junta filas hasta completar una parte y la manda; si el navegador no lee, se deja de leer la base.
struct Salida {
    sender: Sender,
    buffer: String,
    first: bool,
}

impl Salida {
    fn open(&mut self, name: &str) {
        self.buffer.push_str(&format!(",\"{name}\":["));
        self.first = true;
    }

    async fn row(&mut self, row: &impl Serialize) -> laravel::Result<()> {
        if !std::mem::take(&mut self.first) {
            self.buffer.push(',');
        }
        self.buffer.push_str(&serde_json::to_string(row)?);
        if self.buffer.len() >= 64 * 1024 {
            self.sender.send(std::mem::take(&mut self.buffer)).await?;
        }

        Ok(())
    }

    fn close(&mut self) {
        self.buffer.push(']');
    }
}
