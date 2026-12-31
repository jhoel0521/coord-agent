//! Lo que comparten los manejadores de puestos, decisiones y tablero.
use laravel::db::{self, Builder, Json, col, values};
use laravel::model::{create, update};
use laravel::time::ToSpan;
use laravel::time::civil::DateTime;
use laravel::validation::Sometimes;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::coord::aviso::{abortar_si, aviso};
use crate::coord::reglas::PhpBool;
use crate::coord::{events, fecha, leases, settings};
use crate::models::{Card, Credential, Decision, Host, Opcion, Station};

// Topes por PC: sin ellos, una sola puede dejar el tablero sin abrir.
pub const MAX_STATIONS: u64 = 100;
pub const MAX_DECISIONS: u64 = 100;
pub const MAX_DROPPED: usize = 100;

/// La herramienta con la que se conecta el monitor de una PC.
pub const MONITOR: &str = "monitor";

/// El campo `who` de los pedidos de un agente.
#[laravel::input]
#[derive(Clone, Debug)]
pub struct Who {
    #[validate(required, max_length(2000))]
    pub root: String,
    #[validate(required, max_length(120))]
    pub section: String,
    #[validate(required, max_length(255))]
    pub session: String,
}

/// PHP nombra `who.root, who.section, who.session` cuando falta `who` entero: se completa antes de
/// validar, con `request.transform_input(stations::complete_who)`.
pub fn complete_who(input: &mut Map<String, Value>) {
    if !input
        .get("who")
        .and_then(Value::as_object)
        .is_some_and(|who| !who.is_empty())
    {
        input.insert("who".into(), json!({ "root": null, "section": null, "session": null }));
    }
}

/// Lo que PHP hace solo con el `host` de `start` y `report`: vacío es como si no viniera, y su
/// `integer` toma `true` por 1.
pub fn host_input(input: &mut Map<String, Value>) {
    let Some(host) = input.get_mut("host").and_then(Value::as_object_mut) else {
        return;
    };
    if host.is_empty() {
        input.remove("host");
        return;
    }
    for field in ["ram_total_mb", "ram_free_mb", "cpu_threads"] {
        if let Some(value @ Value::Bool(true)) = host.get_mut(field) {
            *value = 1.into();
        }
    }
}

/// El campo `host` de `start` y `report`: lo que no viene no se toca.
#[laravel::input(fills = Host)]
#[derive(Clone, Debug)]
pub struct HostSample {
    #[validate(max_length(120))]
    pub os: Sometimes<Option<String>>,
    #[validate(between(0, 100000000))]
    pub ram_total_mb: Sometimes<Option<i64>>,
    #[validate(between(0, 100000000))]
    pub ram_free_mb: Sometimes<Option<i64>>,
    #[validate(between(0, 100000))]
    pub cpu_threads: Sometimes<Option<i64>>,
    #[validate(between(0.0, 100.0))]
    pub cpu_pct: Sometimes<Option<f64>>,
    #[validate(between(-50.0, 150.0))]
    pub temp_c: Sometimes<Option<f64>>,
}

#[laravel::input]
#[derive(Clone, Debug)]
pub struct OptionInput {
    #[validate(required, max_length(120))]
    pub label: String,
    #[validate(max_length(2000))]
    pub detail: Option<String>,
    #[validate(PhpBool)]
    pub recommended: Sometimes<bool>,
}

/// Una pregunta: el cuerpo de `decisions` y cada elemento de `report.decisions`.
#[laravel::input]
#[derive(Clone, Debug)]
#[validate(anyone)]
pub struct DecisionInput {
    #[validate(required, max_length(2000))]
    pub key: String,
    #[validate(required, max_length(2000))]
    pub question: String,
    #[validate(max_length(2000))]
    pub context: Option<String>,
    #[validate(max_length(2000))]
    pub example: Option<String>,
    #[validate(present, max_items(6))]
    pub options: Vec<OptionInput>,
    #[validate(PhpBool)]
    pub urgent: Sometimes<bool>,
    #[validate(PhpBool)]
    pub multiple: Sometimes<bool>,
}

#[derive(Serialize)]
pub struct Human {
    pub available: bool,
    pub mode: String,
}

/// Cuándo toca el próximo reporte y si la persona está disponible.
#[derive(Serialize)]
pub struct Schedule {
    #[serde(serialize_with = "fecha::ser")]
    pub next_report_at: DateTime,
    pub human: Human,
}

/// Una respuesta que el puesto todavía no aplicó.
#[derive(Serialize)]
pub struct Answer {
    pub id: i64,
    pub key: String,
    pub question: String,
    pub answer: Option<String>,
    #[serde(serialize_with = "fecha::ser_opt")]
    pub answered_at: Option<DateTime>,
}

/// El puesto de `who`, como `find`; anota `seen_at`.
pub async fn resolve(credential: &Credential, who: &Who) -> laravel::Result<Station> {
    let mut station = find(credential, who).await?;
    update!(station {
        seen_at: fecha::ahora()
    })
    .await?;

    Ok(station)
}

/// El puesto de `who` en la PC de la credencial (404 si no existe, 409 si lo ocupa otra sesión).
pub async fn find(credential: &Credential, who: &Who) -> laravel::Result<Station> {
    let station = Station::query()
        .filter(Station::host_id.eq(credential.host_id))
        .filter(Station::root.eq(&who.root))
        .filter(Station::section.eq(&who.section))
        .filter(Station::archived_at.is_null())
        .first()
        .await?;
    let Some(station) = station else {
        return Err(aviso(404, "Ese puesto no existe en esta PC. Corra «coord start»."));
    };
    abortar_si(
        station.session != who.session,
        409,
        "Otra sesión ocupa ahora este puesto. Corra «coord start» o elija otra sección.",
    )?;

    Ok(station)
}

/// `host` tiene que venir de la base dentro del mismo pedido: solo se escribe lo que cambia.
pub async fn update_host(host: &mut Host, sample: &HostSample) -> laravel::Result<()> {
    update!(host {
        seen_at: fecha::ahora(),
        ..sample.clone()
    })
    .await?;

    Ok(())
}

/// Los ids de los puestos sin archivar, para usar como subconsulta.
pub fn active_ids() -> Builder {
    db::table("stations")
        .select(["id"])
        .filter(col("archived_at").is_null())
}

/// Las preguntas que el tablero muestra: una aplicada se ve 24 horas; las de un archivado, no.
pub fn visible_decisions() -> Builder<Decision> {
    Decision::query()
        .filter(Decision::applied_at.is_null() | Decision::applied_at.gt(fecha::ahora() - 1.day()))
        .filter(Decision::station_id.is_in(active_ids()))
}

/// Los ids de todos los puestos de una PC, para usar como subconsulta.
fn stations_of(host_id: i64) -> Builder {
    db::table("stations").select(["id"]).filter(col("host_id").eq(host_id))
}

/// De las importantes sin leer que ya no se reportan quedan las más nuevas de la PC.
pub async fn trim_dropped(host_id: i64) -> laravel::Result<()> {
    let ids: Vec<i64> = Card::query()
        .filter(Card::dropped.eq(true))
        .filter(Card::assigned.eq(false))
        .filter(Card::read_at.is_null())
        .filter(Card::station_id.is_in(stations_of(host_id)))
        .order_by(Card::id.desc())
        .pluck(Card::id)
        .await?;
    if ids.len() > MAX_DROPPED {
        Card::query()
            .filter(Card::id.is_in(&ids[MAX_DROPPED..]))
            .delete()
            .await?;
    }

    Ok(())
}

/// Borra una credencial y lo que dependía de ella. Va dentro de una transacción.
pub async fn revoke(credential: Credential) -> laravel::Result<()> {
    let mut host = Host::find_or_fail(credential.host_id).await?;
    // Los puestos quedan para que otra herramienta los retome; sus reservas, no.
    let puestos = Station::query()
        .filter(Station::host_id.eq(host.id))
        .filter(Station::tool.eq(credential.tool.as_str()))
        .get()
        .await?;
    for puesto in &puestos {
        leases::release_station(puesto).await?;
    }
    if credential.tool == MONITOR {
        update!(host {
            tasks: None,
            tasks_at: None,
            disk_free_mb: None,
            disk_busy_pct: None,
        })
        .await?;
    }
    credential.delete().await?;

    remove_host_if_unused(&host).await
}

/// Una PC sin credenciales ni puestos en uso sale del tablero. Si tiene chats archivados solo se
/// oculta: borrarla se llevaría su historial.
pub async fn remove_host_if_unused(host: &Host) -> laravel::Result<()> {
    let stations = || Station::query().filter(Station::host_id.eq(host.id));
    if Credential::query()
        .filter(Credential::host_id.eq(host.id))
        .exists()
        .await?
        || stations().filter(Station::archived_at.is_null()).exists().await?
    {
        return Ok(());
    }
    if stations().exists().await? {
        db::table("hosts")
            .filter(col("id").eq(host.id))
            .update(values! { hidden_at: fecha::ahora() })
            .await?;
    } else {
        Host::query().filter(Host::id.eq(host.id)).delete().await?;
    }

    Ok(())
}

/// Cuándo toca el próximo reporte y si la persona está disponible.
pub async fn schedule(at: DateTime) -> laravel::Result<Schedule> {
    let clock = settings::reloj().await?;
    let at = fecha::instante(at);

    Ok(Schedule {
        next_report_at: fecha::desde(clock.next(at)),
        human: Human {
            available: !clock.quiet(at),
            mode: settings::all().await?.mode,
        },
    })
}

/// Respuestas que el puesto todavía no aplicó.
pub async fn answers(station: &Station) -> laravel::Result<Vec<Answer>> {
    let decisions = Decision::query()
        .filter(Decision::station_id.eq(station.id))
        .filter(Decision::answered_at.is_not_null())
        .filter(Decision::applied_at.is_null())
        .order_by(Decision::id)
        .get()
        .await?;

    Ok(decisions
        .into_iter()
        .map(|d| Answer {
            id: d.id,
            key: d.key,
            question: d.question,
            answer: d.answer,
            answered_at: d.answered_at,
        })
        .collect())
}

/// Cuántas preguntas del puesto siguen sin aplicar, respondidas o no. Una cerrada no cuenta.
pub async fn pending(station: &Station) -> laravel::Result<u64> {
    Decision::query()
        .filter(Decision::station_id.eq(station.id))
        .filter(Decision::applied_at.is_null())
        .count()
        .await
}

/// Deja una pregunta, dentro de una transacción. El `bool` dice si es nueva (`wasRecentlyCreated`).
/// Repetida e igual no cambia nada; si cambia lo que la persona lee, es otra decisión y la
/// respuesta anterior se borra con ella.
pub async fn ask(station: &Station, input: &DecisionInput) -> laravel::Result<(Decision, bool)> {
    let options: Vec<Opcion> = input
        .options
        .iter()
        .map(|o| Opcion {
            label: o.label.clone(),
            detail: o.detail.clone(),
            recommended: matches!(o.recommended, Sometimes::Present(true)),
        })
        .collect();
    let urgent = matches!(input.urgent, Sometimes::Present(true));
    let multiple = matches!(input.multiple, Sometimes::Present(true));
    abortar_si(
        multiple && options.is_empty(),
        422,
        "Una pregunta de varias respuestas necesita opciones. Agréguelas o quite «multiple».",
    )?;

    let old = Decision::query()
        .filter(Decision::station_id.eq(station.id))
        .filter(Decision::key.eq(&input.key))
        .first()
        .await?;
    let old_id = old.as_ref().map(|d| d.id);
    if let Some(mut old) = old
        && old.question == input.question
        && old.context == input.context
        && old.example == input.example
        && old.options.0 == options
        && old.multiple == multiple
    {
        if old.applied_at.is_none() {
            update!(old { urgent: urgent }).await?;
        }

        return Ok((old, false));
    }

    // La que se reemplaza no cuenta, así repetir una `key` visible nunca choca con el tope.
    let mut visible = visible_decisions().filter(Decision::station_id.is_in(stations_of(station.host_id)));
    if let Some(id) = old_id {
        visible = visible.filter(Decision::id.ne(id));
    }
    if visible.count().await? >= MAX_DECISIONS {
        return Err(aviso(
            422,
            format!(
                "Esta PC ya tiene {MAX_DECISIONS} preguntas en el tablero. No mande preguntas nuevas: pida a la persona que responda las pendientes. Las ya aplicadas salen solas en un día."
            ),
        ));
    }
    if let Some(id) = old_id {
        Decision::query().filter(Decision::id.eq(id)).delete().await?;
    }
    let mut decision = create!(Decision {
        station_id: station.id,
        key: input.key.clone(),
        question: input.question.clone(),
        context: input.context.clone(),
        example: input.example.clone(),
        options: Json(options),
        urgent: urgent,
        multiple: multiple,
    })
    .await?;
    events::question(&mut decision).await?;

    Ok((decision, true))
}
