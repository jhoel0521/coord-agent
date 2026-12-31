//! El reporte de un puesto.
use std::collections::{HashMap, HashSet};

use axum::Extension;
use laravel::db::{self, col, values};
use laravel::http::Json;
use laravel::model::{create, update};
use laravel::prelude::{IntoResponse, Request, Response};
use laravel::time::ToSpan;
use laravel::validation::{InvalidInput, Sometimes, ValidationError};
use serde::Serialize;
use serde_json::Value;

use crate::coord::aviso::{abortar_si, aviso};
use crate::coord::events::{self, Inbox, New};
use crate::coord::reglas::PhpBool;
use crate::coord::stations::{self, Answer, DecisionInput, HostSample, Schedule, Who};
use crate::coord::{fecha, notifier};
use crate::http::middleware::agent::Agent;
use crate::models::{Card, Decision, Host, Station};

#[laravel::input]
#[validate(anyone)]
struct Reporte {
    #[validate(required)]
    host: HostSample,
    #[validate(required, one_of(["working", "waiting", "blocked", "idle", "done"]))]
    status: String,
    #[validate(max_length(120))]
    goal: Option<String>,
    #[validate(max_length(2000))]
    note: Option<String>,
    #[validate(required, between(0, 1000000000))]
    done: i64,
    #[validate(required, between(0, 1000000000))]
    total: i64,
    #[validate(present, max_items(12))]
    cards: Vec<Tarjeta>,
    // `Sometimes`: sin el campo está bien, pero `null` no.
    #[validate(max_items(12))]
    decisions: Sometimes<Vec<DecisionInput>>,
}

#[laravel::input]
struct Tarjeta {
    #[validate(required, max_length(2000))]
    key: String,
    #[validate(required, one_of(["doing", "todo", "done"]))]
    col: String,
    #[validate(PhpBool)]
    important: Sometimes<bool>,
    #[validate(required, max_length(120))]
    title: String,
    #[validate(max_length(2000))]
    summary: Option<String>,
    #[validate(max_length(120))]
    section: Option<String>,
    #[validate(max_length(120))]
    eta: Option<String>,
    #[serde(rename = "ref")]
    #[validate(max_length(500))]
    referencia: Option<String>,
    /// La tarea de la persona que toma con esta tarjeta.
    task: Option<i64>,
}

#[laravel::input]
#[validate(anyone)]
struct Quien {
    #[validate(required)]
    who: Who,
}

/// El orden en que PHP nombra los campos: primero los fijos y después los de cada lista, por campo.
const ORDEN: &[&str] = &[
    "host",
    "host.os",
    "host.ram_total_mb",
    "host.ram_free_mb",
    "host.cpu_threads",
    "host.cpu_pct",
    "host.temp_c",
    "status",
    "goal",
    "note",
    "done",
    "total",
    "cards",
    "decisions",
    "cards.*.key",
    "cards.*.col",
    "cards.*.important",
    "cards.*.title",
    "cards.*.summary",
    "cards.*.section",
    "cards.*.eta",
    "cards.*.ref",
    "cards.*.task",
    "decisions.*.key",
    "decisions.*.question",
    "decisions.*.context",
    "decisions.*.example",
    "decisions.*.options",
    "decisions.*.options.*.label",
    "decisions.*.options.*.detail",
    "decisions.*.options.*.recommended",
    "decisions.*.urgent",
    "decisions.*.multiple",
    "who.root",
    "who.section",
    "who.session",
];

/// Los errores del framework, nombrados y ordenados como los de PHP.
fn como_php(campos: impl IntoIterator<Item = String>) -> InvalidInput {
    let mut campos: Vec<String> = campos
        .into_iter()
        .flat_map(|campo| {
            // Un elemento que no es un objeto: PHP nombra sus campos obligatorios.
            let faltan: &[&str] = match campo.split('.').collect::<Vec<_>>()[..] {
                ["cards", _] => &["key", "col", "title"],
                ["decisions", _] => &["key", "question", "options"],
                ["options", _] | ["decisions", _, "options", _] => &["label"],
                _ => return vec![campo],
            };
            faltan.iter().map(|falta| format!("{campo}.{falta}")).collect()
        })
        .collect();
    campos.sort_by_cached_key(|campo| {
        let mut indices = Vec::new();
        let patron: Vec<&str> = campo
            .split('.')
            .map(|parte| match parte.parse::<usize>() {
                Ok(indice) => {
                    indices.push(indice);
                    "*"
                }
                Err(_) => parte,
            })
            .collect();
        let patron = patron.join(".");
        (
            ORDEN.iter().position(|uno| *uno == patron).unwrap_or(ORDEN.len()),
            indices,
        )
    });
    campos.dedup();

    campos
        .into_iter()
        .fold(InvalidInput::new(), |errores, campo| errores.with(campo, "no válido"))
}

pub(crate) fn fallo(error: ValidationError) -> laravel::Error {
    match error {
        ValidationError::Invalid(errores) => como_php(errores.errors().keys().cloned()).into(),
        otro => otro.into(),
    }
}

async fn validar(request: &mut Request) -> laravel::Result<(Reporte, Who)> {
    request.transform_input(|input| {
        stations::complete_who(input);
        stations::host_input(input);
        // El `integer` de PHP toma `true` por 1.
        for campo in ["done", "total"] {
            if input.get(campo) == Some(&Value::Bool(true)) {
                input.insert(campo.into(), 1.into());
            }
        }
    });
    let reporte: Reporte = request.validate().await.map_err(fallo)?;

    let mut veces = HashMap::new();
    for tarjeta in &reporte.cards {
        *veces.entry(tarjeta.key.as_str()).or_insert(0) += 1;
    }
    let repetidas = reporte
        .cards
        .iter()
        .enumerate()
        .filter(|(_, t)| veces[t.key.as_str()] > 1);
    let mal: Vec<String> = repetidas.map(|(i, _)| format!("cards.{i}.key")).collect();
    if !mal.is_empty() {
        return Err(como_php(mal).into());
    }
    for (i, tarjeta) in reporte.cards.iter().enumerate() {
        if let Some(number) = reservada(&tarjeta.key) {
            return Err(aviso(
                422,
                format!(
                    "La clave «{}» está reservada. Para tomar la tarea {number}, use una clave suya y agregue \"task\": {number}.",
                    tarjeta.key
                ),
            ));
        }
        if tarjeta.task.is_some() && reporte.cards[..i].iter().any(|otra| otra.task == tarjeta.task) {
            return Err(como_php([format!("cards.{i}.task")]).into());
        }
    }

    // Aparte, porque PHP mira `who` después: sus errores no se juntan con los demás.
    let quien: Quien = request.validate().await.map_err(fallo)?;

    Ok((reporte, quien.who))
}

/// El número de una clave como `task-12`, que pone el servidor.
fn reservada(key: &str) -> Option<&str> {
    key.strip_prefix("task-")
        .filter(|number| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
}

#[derive(Serialize)]
struct Respuesta {
    #[serde(flatten)]
    horario: Schedule,
    answers: Vec<Answer>,
    unread_important: u64,
    inbox: Vec<Inbox>,
}

struct Guardado {
    respuesta: Respuesta,
    tarjetas: Vec<Card>,
    preguntas: Vec<Decision>,
}

pub async fn store(Extension(agent): Extension<Agent>, mut request: Request) -> laravel::Result<Response> {
    let (reporte, who) = validar(&mut request).await?;

    let guardado = db::transaction(async |_| guardar(&agent, &reporte, &who).await).await?;
    // El reporte ya está confirmado: un aviso que falle no puede convertirlo en error.
    if let Err(error) = avisar(&guardado).await {
        tracing::error!(%error, "No se pudo avisar del reporte");
    }

    Ok(Json(guardado.respuesta).into_response())
}

async fn avisar(guardado: &Guardado) -> laravel::Result<()> {
    if guardado.respuesta.horario.human.available {
        notifier::person_is_back().await?;
    }
    for tarjeta in &guardado.tarjetas {
        notifier::important_card(tarjeta).await?;
    }
    for pregunta in &guardado.preguntas {
        notifier::decision_created(pregunta).await?;
    }

    Ok(())
}

async fn guardar(agent: &Agent, reporte: &Reporte, who: &Who) -> laravel::Result<Guardado> {
    let mut station = stations::resolve(&agent.credential, who).await?;
    let mut host = Host::find_or_fail(agent.credential.host_id).await?;
    stations::update_host(&mut host, &reporte.host).await?;

    let goal = reporte.goal.clone().unwrap_or_else(|| station.goal.clone());
    let se_bloquea = reporte.status == "blocked" && station.status != "blocked";
    let nota_nueva = reporte.note.is_some() && reporte.note != station.note;
    update!(station {
        status: reporte.status.clone(),
        goal: goal,
        note: reporte.note.clone(),
        done: reporte.done,
        total: reporte.total,
        reported_at: Some(fecha::ahora()),
    })
    .await?;

    let tarjetas = reemplazar(&station, &reporte.cards).await?;
    let mut preguntas = Vec::new();
    if let Sometimes::Present(decisions) = &reporte.decisions {
        for input in decisions {
            let (pregunta, nueva) = stations::ask(&station, input).await?;
            if nueva {
                preguntas.push(pregunta);
            }
        }
    }

    if se_bloquea || nota_nueva {
        let new = New {
            kind: if se_bloquea { "blocked" } else { "note" },
            author: "agent",
            text: reporte.note.clone(),
            ..New::default()
        };
        events::add(station.id, new).await?;
    }

    // Un reporte que llega hasta 2 minutos antes cuenta como el de esa hora.
    let horario = stations::schedule(fecha::ahora() + 2.minutes()).await?;
    let answers = stations::answers(&station).await?;
    let unread_important = Card::query()
        .filter(Card::station_id.eq(station.id))
        .filter(Card::important.eq(true))
        .filter(Card::read_at.is_null())
        .count()
        .await?;

    Ok(Guardado {
        respuesta: Respuesta {
            horario,
            answers,
            unread_important,
            inbox: events::inbox(station.id).await?,
        },
        tarjetas,
        preguntas,
    })
}

/// Lo que hay que anotar de una tarjeta que cambió. `antes` es su columna y si era importante.
fn hecho(antes: Option<&(String, bool)>, card: &Card) -> Option<&'static str> {
    match card.col.as_str() {
        col if antes.is_some_and(|(antes, _)| antes == col) => {}
        "doing" => return Some("card_started"),
        "done" => return Some("card_done"),
        _ => {}
    }

    (card.important && !antes.is_some_and(|(_, important)| *important)).then_some("card_important")
}

/// Toma la tarea que asignó la persona: la tarjeta provisional deja su lugar a la del agente.
/// 422 si no es de este puesto, si la rechazó o si ya la tiene otra tarjeta.
async fn tomar(
    anteriores: &mut HashMap<String, Card>,
    tomadas: &HashSet<i64>,
    indice: usize,
    station: &Station,
    card: &Tarjeta,
) -> laravel::Result<()> {
    let Some(task) = card.task else {
        return Ok(());
    };
    if anteriores.get(&card.key).and_then(|c| c.task_event_id) == Some(task) {
        return Ok(());
    }
    let campo = format!("cards.{indice}.task");
    let hecho = events::belongs(station.id, task, &campo).await?;
    let rechazada = db::table("events")
        .filter(col("station_id").eq(station.id))
        .filter(col("kind").eq("task_declined"))
        .filter(col("reply_to").eq(task))
        .exists()
        .await?;
    abortar_si(
        hecho.kind != "task" || rechazada || tomadas.contains(&task),
        422,
        format!(
            "La tarea {task} no se puede tomar con «{}»: no es suya, ya la tomó o la rechazó.",
            card.key
        ),
    )?;

    if let Some(provisional) = anteriores.remove(&format!("task-{task}")) {
        provisional.delete().await?;
    }

    events::answered(station.id, task).await
}

/// Las tarjetas del reporte reemplazan a las anteriores. Devuelve las importantes nuevas.
async fn reemplazar(station: &Station, cards: &[Tarjeta]) -> laravel::Result<Vec<Card>> {
    let mut anteriores: HashMap<String, Card> = Card::query()
        .filter(Card::station_id.eq(station.id))
        .get()
        .await?
        .into_iter()
        .map(|card| (card.key.clone(), card))
        .collect();
    // Antes de recorrerlas, porque cada una sale de `anteriores` al llegar su turno.
    let tomadas: HashSet<i64> = anteriores
        .values()
        .filter(|card| !card.assigned)
        .filter_map(|card| card.task_event_id)
        .collect();
    let mut nuevas = Vec::new();

    for (position, tarjeta) in (0_i64..).zip(cards) {
        let important = matches!(tarjeta.important, Sometimes::Present(true));
        tomar(&mut anteriores, &tomadas, position as usize, station, tarjeta).await?;
        let Some(mut card) = anteriores.remove(&tarjeta.key) else {
            let mut card = create!(Card {
                station_id: station.id,
                key: tarjeta.key.clone(),
                col: tarjeta.col.clone(),
                important: important,
                title: tarjeta.title.clone(),
                summary: tarjeta.summary.clone(),
                section: tarjeta.section.clone(),
                eta: tarjeta.eta.clone(),
                referencia: tarjeta.referencia.clone(),
                position: position,
                dropped: false,
                task_event_id: tarjeta.task,
            })
            .await?;
            if let Some(kind) = hecho(None, &card) {
                events::card(&mut card, kind).await?;
            }
            if important {
                nuevas.push(card);
            }
            continue;
        };

        let novedad = card.title != tarjeta.title || card.col != tarjeta.col || (important && !card.important);
        let cambio = novedad
            || card.important != important
            || card.summary != tarjeta.summary
            || card.section != tarjeta.section
            || card.eta != tarjeta.eta
            || card.referencia != tarjeta.referencia
            || (tarjeta.task.is_some() && card.task_event_id != tarjeta.task);
        if cambio {
            let antes = (card.col.clone(), card.important);
            let task = tarjeta.task.or(card.task_event_id);
            let read_at = if novedad { None } else { card.read_at };
            update!(card {
                col: tarjeta.col.clone(),
                important: important,
                title: tarjeta.title.clone(),
                summary: tarjeta.summary.clone(),
                section: tarjeta.section.clone(),
                eta: tarjeta.eta.clone(),
                referencia: tarjeta.referencia.clone(),
                position: position,
                dropped: false,
                read_at: read_at,
                task_event_id: task,
            })
            .await?;
            if let Some(kind) = hecho(Some(&antes), &card) {
                events::card(&mut card, kind).await?;
            }
        } else if card.position != position || card.dropped {
            // Cambiar solo de lugar no es una novedad: `updated_at` se queda.
            db::table("cards")
                .filter(col("id").eq(card.id))
                .update(values! { position: position, dropped: false })
                .await?;
        }
    }

    // Lo que ya no viene se borra, salvo lo importante o la prueba cortada que la persona no leyó.
    // Una tarea sin tomar no se toca: el agente todavía puede no haberla visto.
    let (quedan, sobran): (Vec<Card>, Vec<Card>) = anteriores
        .into_values()
        .filter(|card| !card.assigned)
        .partition(|card| card.read_at.is_none() && (card.important || card.key.starts_with("kill-")));
    let ids = |cards: &[Card]| cards.iter().map(|card| card.id).collect::<Vec<_>>();
    db::table("cards")
        .filter(col("id").is_in(ids(&quedan)))
        .update(values! { dropped: true })
        .await?;
    db::table("cards")
        .filter(col("id").is_in(ids(&sobran)))
        .delete()
        .await?;
    stations::trim_dropped(station.host_id).await?;

    Ok(nuevas)
}
