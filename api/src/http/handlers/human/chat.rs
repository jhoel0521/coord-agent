//! El chat con cada agente: leer su historial, escribirle, asignarle tareas y buscar.
use std::collections::HashMap;

use laravel::container::Inject;
use laravel::db::{self, FromRow, col, values};
use laravel::http::StatusCode;
use laravel::model::create;
use laravel::prelude::{IntoResponse, Json, Request, Response};
use laravel::routing::Params;
use laravel::time::civil::DateTime;
use serde::Serialize;
use serde_json::{Value, json};

use crate::coord::aviso::{abortar_si, aviso};
use crate::coord::events::{self, COLUMNS, Event, Last, New, PAGE};
use crate::coord::fecha;
use crate::coord::presencia::Presencia;
use crate::models::{Card, Host, Station};

/// Las tareas sin tomar van después de lo que reporta el agente.
const LAST_POSITION: i64 = 1000;

#[derive(Serialize)]
struct Chat {
    id: i64,
    project: String,
    section: String,
    tool: String,
    host: String,
    #[serde(serialize_with = "fecha::ser_opt")]
    archived_at: Option<DateTime>,
    read_event_id: Option<i64>,
}

/// Si el agente ya recibió o contestó lo que escribió la persona.
#[derive(Serialize, FromRow)]
struct Receipt {
    id: i64,
    #[serde(serialize_with = "fecha::ser_opt")]
    delivered_at: Option<DateTime>,
    #[serde(serialize_with = "fecha::ser_opt")]
    answered_at: Option<DateTime>,
}

#[derive(Serialize)]
struct Page {
    chat: Chat,
    events: Vec<Event>,
    has_older: bool,
    has_newer: bool,
    receipts: Vec<Receipt>,
}

fn invalid(fields: &str) -> laravel::Error {
    aviso(422, format!("Revise estos datos y vuelva a intentar: {fields}."))
}

/// Los hechos del chat, del más viejo al más nuevo. Pedirlos dice que la persona lo tiene a la vista.
pub async fn events(
    presencia: Inject<Presencia>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Response> {
    let station = Station::find_or_fail(id).await?;
    let query = request.uri().query().unwrap_or_default().to_owned();
    let asked: Vec<(&str, i64)> = query
        .split('&')
        .filter_map(|part| part.split_once('='))
        .filter(|(name, _)| matches!(*name, "before" | "after" | "around"))
        .map(|(name, value)| Ok((name, value.parse().map_err(|_| invalid(name))?)))
        .collect::<laravel::Result<_>>()?;
    if asked.len() > 1 {
        return Err(invalid(
            &asked.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(", "),
        ));
    }
    presencia.chats.mark(station.id);

    let base = || db::table("events").select(COLUMNS).filter(col("station_id").eq(id));
    let older = async |than: i64, limit: usize| -> laravel::Result<(Vec<Event>, bool)> {
        let mut rows: Vec<Event> = base()
            .filter(col("id").lt(than))
            .order_by(col("id").desc())
            .limit(limit as u64 + 1)
            .get()
            .await?;
        let more = rows.len() > limit;
        rows.truncate(limit);
        rows.reverse();

        Ok((rows, more))
    };
    let newer = async |than: i64, limit: usize| -> laravel::Result<(Vec<Event>, bool)> {
        let mut rows: Vec<Event> = base()
            .filter(col("id").gt(than))
            .order_by("id")
            .limit(limit as u64 + 1)
            .get()
            .await?;
        let more = rows.len() > limit;
        rows.truncate(limit);

        Ok((rows, more))
    };

    let mode = asked.first().copied();
    let (events, has_older, has_newer) = match mode {
        None => {
            let (rows, more) = older(i64::MAX, PAGE).await?;
            (rows, more, false)
        }
        Some(("before", than)) => {
            let (rows, more) = older(than, PAGE).await?;
            let rest = base().filter(col("id").ge(than)).exists().await?;
            (rows, more, rest)
        }
        Some(("after", than)) => {
            let (rows, more) = newer(than, PAGE).await?;
            let rest = base().filter(col("id").le(than)).exists().await?;
            (rows, rest, more)
        }
        Some((_, center)) => {
            let event = events::belongs(id, center, "around").await?;
            let (mut rows, before) = older(center, 25).await?;
            rows.push(event);
            let (after, more) = newer(center, 24).await?;
            rows.extend(after);
            (rows, before, more)
        }
    };
    // Al consultar lo nuevo, la web actualiza lo que ya mandó sin volver a pedir lo viejo.
    let receipts = if matches!(mode, None | Some(("after", _))) {
        db::table("events")
            .select(["id", "delivered_at", "answered_at"])
            .filter(col("station_id").eq(id))
            .filter(col("author").eq("person"))
            .filter(col("kind").is_in(["message", "task"]))
            .order_by(col("id").desc())
            .limit(PAGE as u64)
            .get()
            .await?
    } else {
        Vec::new()
    };
    let host = Host::find_or_fail(station.host_id).await?.name;

    Ok(Json(Page {
        chat: Chat {
            id: station.id,
            project: station.project,
            section: station.section,
            tool: station.tool,
            host,
            archived_at: station.archived_at,
            read_event_id: station.read_event_id,
        },
        events,
        has_older,
        has_newer,
        receipts,
    })
    .into_response())
}

#[laravel::input]
#[validate(anyone)]
struct Envio {
    #[validate(required, one_of(["message", "task"]))]
    kind: String,
    #[validate(max_length(120))]
    title: Option<String>,
    #[validate(max_length(4000))]
    text: Option<String>,
    reply_to: Option<i64>,
    #[validate(required, max_length(64))]
    client_id: String,
}

/// Un mensaje o una tarea para el agente. Si su sesión está cerrada, lo recibe al volver.
pub async fn send(Params(id): Params<i64>, request: Request) -> laravel::Result<Response> {
    let input: Envio = request.validate().await?;
    let task = input.kind == "task";
    if task && input.title.is_none() {
        return Err(invalid("title"));
    }
    if !task && input.text.is_none() {
        return Err(invalid("text"));
    }

    let (event, nuevo) = db::transaction(async |_| {
        let station = Station::find_or_fail(id).await?;
        if let Some(event) = events::repeated(id, "person", &input.client_id).await? {
            return Ok((event, false));
        }
        abortar_si(
            station.archived_at.is_some(),
            409,
            "Ese agente está archivado y ya no recibe mensajes.",
        )?;
        if let Some(reply_to) = input.reply_to {
            events::belongs(id, reply_to, "reply_to").await?;
        }
        let new = New {
            kind: if task { "task" } else { "message" },
            author: "person",
            title: input.title.clone().filter(|_| task),
            text: input.text.clone(),
            reply_to: input.reply_to.filter(|_| !task),
            client_id: Some(input.client_id.clone()),
            ..New::default()
        };
        let event_id = events::add(id, new).await?;
        if task {
            create!(Card {
                station_id: id,
                key: format!("task-{event_id}"),
                col: "todo",
                title: input.title.clone().unwrap_or_default(),
                summary: input.text.clone(),
                position: LAST_POSITION,
                read_at: Some(fecha::ahora()),
                event_id: Some(event_id),
                task_event_id: Some(event_id),
                assigned: true,
            })
            .await?;
        }

        Ok((events::belongs(id, event_id, "id").await?, true))
    })
    .await?;
    let status = if nuevo { StatusCode::CREATED } else { StatusCode::OK };

    Ok((status, Json(event)).into_response())
}

#[laravel::input]
#[validate(anyone)]
struct Lectura {
    #[validate(required)]
    up_to: i64,
}

/// Leyó hasta ese hecho. Nunca retrocede, así dos dispositivos no se pisan.
pub async fn read(Params(id): Params<i64>, request: Request) -> laravel::Result<Response> {
    let Lectura { up_to } = request.validate().await?;
    db::transaction(async |_| {
        Station::find_or_fail(id).await?;
        events::belongs(id, up_to, "up_to").await?;
        db::table("stations")
            .filter(col("id").eq(id))
            .filter(col("read_event_id").is_null() | col("read_event_id").lt(up_to))
            .update(values! { read_event_id: up_to })
            .await?;

        Ok(())
    })
    .await?;
    let unread = events::unread(Some(id)).await?.first().map_or(0, |(_, total)| *total);

    Ok(Json(json!({ "unread": unread })).into_response())
}

/// Los chats de los agentes que la persona quitó.
pub async fn archived() -> laravel::Result<Response> {
    #[derive(Serialize, FromRow)]
    struct Row {
        id: i64,
        project: String,
        section: String,
        tool: String,
        host: String,
        #[serde(serialize_with = "fecha::ser_opt")]
        archived_at: Option<DateTime>,
    }
    #[derive(Serialize)]
    struct Archived {
        #[serde(flatten)]
        row: Row,
        last_event: Option<Last>,
    }
    let rows: Vec<Row> = db::connection("sqlite")?
        .query(
            "SELECT s.id, s.project, s.section, s.tool, h.name AS host, s.archived_at \
             FROM stations s JOIN hosts h ON h.id = s.host_id \
             WHERE s.archived_at IS NOT NULL ORDER BY s.archived_at DESC, s.id DESC",
        )
        .select_as()
        .await?;
    let mut last: HashMap<i64, Last> = events::last(true).await?.into_iter().collect();
    let chats: Vec<Archived> = rows
        .into_iter()
        .map(|row| Archived {
            last_event: last.remove(&row.id),
            row,
        })
        .collect();

    Ok(Json(json!({ "chats": chats })).into_response())
}

#[laravel::query]
struct Busqueda {
    #[default]
    q: String,
}

/// Busca en todos los chats, también en los archivados, de lo más nuevo a lo más viejo.
pub async fn search(request: Request) -> laravel::Result<Response> {
    #[derive(FromRow)]
    struct Row {
        id: i64,
        station_id: i64,
        project: String,
        section: String,
        tool: String,
        host: String,
        archived: bool,
        kind: String,
        author: String,
        title: Option<String>,
        text: Option<String>,
        created_at: DateTime,
    }
    let Busqueda { q } = request.query().await?;
    let q = q.trim();
    if !(2..=100).contains(&q.chars().count()) {
        return Err(aviso(422, "Escriba entre 2 y 100 letras para buscar."));
    }
    // El framework no admite `\` dentro del SQL: se escapa con `!`.
    let pattern = format!("%{}%", q.replace('!', "!!").replace('%', "!%").replace('_', "!_"));
    // `CROSS JOIN` recorre los hechos desde el último y para al completar la lista.
    let mut rows: Vec<Row> = db::query!(
        "SELECT e.id, e.station_id, s.project, s.section, s.tool, h.name AS host, \
         s.archived_at IS NOT NULL AS archived, e.kind, e.author, e.title, e.text, e.created_at \
         FROM events e CROSS JOIN stations s CROSS JOIN hosts h \
         WHERE s.id = e.station_id AND h.id = s.host_id \
         AND (e.title LIKE {pattern} ESCAPE '!' OR e.text LIKE {pattern} ESCAPE '!') \
         ORDER BY e.id DESC LIMIT 51"
    )
    .select_as()
    .await?;
    let more = rows.len() > PAGE;
    rows.truncate(PAGE);
    let results: Vec<Value> = rows
        .into_iter()
        .map(|row| {
            // El resumen muestra la parte donde está la palabra.
            let has = |part: &Option<String>| {
                part.as_ref()
                    .is_some_and(|text| text.to_ascii_lowercase().contains(&q.to_ascii_lowercase()))
            };
            let body = if has(&row.title) || !has(&row.text) {
                row.title.or(row.text)
            } else {
                row.text
            };
            json!({
                "event_id": row.id,
                "chat_id": row.station_id,
                "project": row.project,
                "section": row.section,
                "tool": row.tool,
                "host": row.host,
                "archived": row.archived,
                "kind": row.kind,
                "author": row.author,
                "excerpt": events::excerpt(&body.unwrap_or_default(), Some(q)),
                "at": fecha::json(row.created_at),
            })
        })
        .collect();

    Ok(Json(json!({ "results": results, "more": more })).into_response())
}
