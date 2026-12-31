//! La línea de vida de cada agente (tabla `events`): lo escrito no cambia y lleva copia de lo que
//! muestra, porque las tarjetas y las preguntas sí se borran.
use laravel::db::{self, FromRow, col, values};
use laravel::time::civil::DateTime;
use serde::Serialize;
use serde_json::{Value, json};

use crate::coord::aviso::aviso;
use crate::coord::fecha;
use crate::models::{Card, Decision};

/// Cuántos hechos o mensajes van en una respuesta.
pub const PAGE: usize = 50;
/// Letras de un resumen.
const EXCERPT: usize = 120;
/// Lo que cuenta como sin leer. Va escrito en el SQL, sin parámetros.
/// Con estas mismas palabras: así SQLite usa el índice `events_unread`.
const UNREAD: &str = "e.author = 'agent' AND e.kind IN \
    ('message', 'question', 'applied', 'card_done', 'card_important', 'blocked')";
/// Con estas mismas palabras: así SQLite usa el índice `events_inbox`.
const INBOX: &str = "author = 'person' AND kind IN ('message', 'task') AND delivered_at IS NULL";

#[derive(Default)]
pub struct New {
    pub kind: &'static str,
    pub author: &'static str,
    pub title: Option<String>,
    pub text: Option<String>,
    pub data: Option<Value>,
    pub reply_to: Option<i64>,
    pub client_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, FromRow)]
pub struct Event {
    pub id: i64,
    pub kind: String,
    pub author: String,
    pub title: Option<String>,
    pub text: Option<String>,
    #[db(json)]
    pub data: Option<Value>,
    pub reply_to: Option<i64>,
    #[serde(rename = "at", serialize_with = "fecha::ser")]
    pub created_at: DateTime,
    #[serde(serialize_with = "fecha::ser_opt")]
    pub delivered_at: Option<DateTime>,
    #[serde(serialize_with = "fecha::ser_opt")]
    pub answered_at: Option<DateTime>,
}

pub const COLUMNS: [&str; 10] = [
    "id",
    "kind",
    "author",
    "title",
    "text",
    "data",
    "reply_to",
    "created_at",
    "delivered_at",
    "answered_at",
];

/// Lo último que pasó en un chat.
#[derive(Clone, Debug, Serialize)]
pub struct Last {
    pub id: i64,
    pub kind: String,
    pub author: String,
    pub excerpt: String,
    #[serde(serialize_with = "fecha::ser")]
    pub at: DateTime,
}

/// Un mensaje o una tarea de la persona que `coord` todavía no le mostró al agente.
#[derive(Serialize, FromRow)]
pub struct Inbox {
    pub id: i64,
    pub kind: String,
    pub title: Option<String>,
    pub text: Option<String>,
    pub reply_to: Option<i64>,
    #[serde(rename = "at", serialize_with = "fecha::ser")]
    pub created_at: DateTime,
}

/// Agrega un hecho al final del chat. Va dentro de una transacción.
pub async fn add(station_id: i64, new: New) -> laravel::Result<i64> {
    let id = db::table("events")
        .insert_get_id(
            values! {
                station_id: station_id,
                kind: new.kind,
                author: new.author,
                title: new.title,
                text: new.text,
                data: new.data.map(|data| data.to_string()),
                reply_to: new.reply_to,
                client_id: new.client_id,
                created_at: fecha::ahora(),
            },
            "id",
        )
        .await?;
    // Sin pasar por el modelo: un hecho nuevo no cambia el `updated_at` del puesto.
    db::table("stations")
        .filter(col("id").eq(station_id))
        .update(values! { last_event_id: id })
        .await?;

    Ok(id)
}

pub async fn find(station_id: i64, id: i64) -> laravel::Result<Option<Event>> {
    db::table("events")
        .select(COLUMNS)
        .filter(col("station_id").eq(station_id))
        .filter(col("id").eq(id))
        .first()
        .await
}

/// El hecho que ya se guardó con ese `client_id`: así un reintento no lo repite.
pub async fn repeated(station_id: i64, author: &str, client_id: &str) -> laravel::Result<Option<Event>> {
    db::table("events")
        .select(COLUMNS)
        .filter(col("station_id").eq(station_id))
        .filter(col("author").eq(author))
        .filter(col("client_id").eq(client_id))
        .first()
        .await
}

/// 422 si ese hecho no es de este chat.
pub async fn belongs(station_id: i64, id: i64, field: &str) -> laravel::Result<Event> {
    find(station_id, id)
        .await?
        .ok_or_else(|| aviso(422, format!("Revise estos datos y vuelva a intentar: {field}.")))
}

/// Lo que la persona escribió y el agente no vio, del más viejo al más nuevo.
pub async fn inbox(station_id: i64) -> laravel::Result<Vec<Inbox>> {
    db::table("events")
        .select(["id", "kind", "title", "text", "reply_to", "created_at"])
        .filter(col("station_id").eq(station_id))
        .filter(db::raw!(db::AssertSqlSafe(INBOX)))
        .order_by("id")
        .limit(PAGE as u64)
        .get()
        .await
}

/// Anota que `coord` se los mostró al agente. Los ajenos o ya vistos se ignoran.
pub async fn seen(station_id: i64, ids: &[i64]) -> laravel::Result<()> {
    db::table("events")
        .filter(col("station_id").eq(station_id))
        .filter(col("id").is_in(ids))
        .filter(db::raw!(db::AssertSqlSafe(INBOX)))
        .update(values! { delivered_at: fecha::ahora() })
        .await?;

    Ok(())
}

/// El agente contestó, tomó o rechazó: quien contesta también lo recibió.
pub async fn answered(station_id: i64, id: i64) -> laravel::Result<()> {
    seen(station_id, &[id]).await?;
    db::table("events")
        .filter(col("station_id").eq(station_id))
        .filter(col("id").eq(id))
        .filter(col("author").eq("person"))
        .filter(col("kind").is_in(["message", "task"]))
        .filter(col("answered_at").is_null())
        .update(values! { answered_at: fecha::ahora() })
        .await?;

    Ok(())
}

/// Una pregunta nueva; deja anotado su hecho en la fila.
pub async fn question(decision: &mut Decision) -> laravel::Result<()> {
    let id = add(
        decision.station_id,
        New {
            kind: "question",
            author: "agent",
            text: Some(decision.question.clone()),
            data: Some(json!({
                "decision_id": decision.id,
                "context": decision.context,
                "example": decision.example,
                "options": decision.options.0,
                "urgent": decision.urgent,
                "multiple": decision.multiple,
            })),
            ..New::default()
        },
    )
    .await?;
    db::table("decisions")
        .filter(col("id").eq(decision.id))
        .update(values! { event_id: id })
        .await?;
    decision.event_id = Some(id);

    Ok(())
}

/// Lo que cambió en una tarjeta; deja anotado su hecho en la fila.
pub async fn card(card: &mut Card, kind: &'static str) -> laravel::Result<()> {
    let id = add(
        card.station_id,
        New {
            kind,
            author: "agent",
            title: Some(card.title.clone()),
            text: card.summary.clone(),
            data: Some(json!({
                "section": card.section,
                "eta": card.eta,
                "ref": card.referencia,
                "important": card.important,
            })),
            reply_to: card.task_event_id,
            ..New::default()
        },
    )
    .await?;
    db::table("cards")
        .filter(col("id").eq(card.id))
        .update(values! { event_id: id })
        .await?;
    card.event_id = Some(id);

    Ok(())
}

/// Hasta dónde se cuenta lo no leído de un chat: la web muestra «99+».
const UNREAD_MAX: i64 = 100;

/// Cuántos hechos de cada chat no leyó la persona, en una sola consulta. Los que están al día no figuran.
pub async fn unread(station_id: Option<i64>) -> laravel::Result<Vec<(i64, i64)>> {
    #[derive(FromRow)]
    struct Row {
        station_id: i64,
        total: i64,
    }
    let sql = format!(
        "SELECT s.id AS station_id, (SELECT count(*) FROM (SELECT 1 FROM events e WHERE e.station_id = s.id \
         AND e.id > coalesce(s.read_event_id, 0) AND {UNREAD} LIMIT {UNREAD_MAX})) AS total \
         FROM stations s WHERE {}",
        match station_id {
            Some(id) => format!("s.id = {id}"),
            None => "s.archived_at IS NULL".to_owned(),
        }
    );
    let rows: Vec<Row> = db::connection("sqlite")?
        .query(db::AssertSqlSafe(sql))
        .select_as()
        .await?;

    Ok(rows
        .into_iter()
        .filter(|row| row.total > 0)
        .map(|row| (row.station_id, row.total))
        .collect())
}

/// Un mensaje de un agente que la persona no leyó.
#[derive(Serialize, FromRow)]
pub struct Unread {
    pub id: i64,
    pub station_id: i64,
    pub text: Option<String>,
    pub reply_to: Option<i64>,
    #[serde(rename = "at", serialize_with = "fecha::ser")]
    pub created_at: DateTime,
}

/// Los mensajes de agentes sin leer de todos los chats, del más viejo al más nuevo.
pub async fn unread_messages() -> laravel::Result<Vec<Unread>> {
    // `CROSS JOIN` fija el orden: de cada puesto, solo lo posterior a lo leído. Los textos se buscan
    // después, para que elegir los 50 salga entero del índice.
    let sql = format!(
        "SELECT id, station_id, text, reply_to, created_at FROM events WHERE id IN ( \
         SELECT e.id FROM stations s CROSS JOIN events e \
         WHERE e.station_id = s.id AND e.id > coalesce(s.read_event_id, 0) \
         AND {UNREAD} AND e.kind = 'message' AND s.archived_at IS NULL ORDER BY e.id LIMIT 50) ORDER BY id"
    );
    db::connection("sqlite")?
        .query(db::AssertSqlSafe(sql))
        .select_as()
        .await
}

/// Los mensajes sin leer de un chat, para el resumen de los avisos.
#[derive(FromRow)]
pub struct Waiting {
    pub station_id: i64,
    pub project: String,
    pub text: Option<String>,
    pub total: i64,
}

pub async fn unread_by_chat() -> laravel::Result<Vec<Waiting>> {
    // Con un solo `min`, SQLite toma `text` de esa misma fila: el primer mensaje.
    let sql = format!(
        "SELECT s.id AS station_id, s.project, e.text, count(*) AS total, min(e.id) AS first \
         FROM stations s CROSS JOIN events e \
         WHERE e.station_id = s.id AND e.id > coalesce(s.read_event_id, 0) \
         AND {UNREAD} AND e.kind = 'message' AND s.archived_at IS NULL \
         GROUP BY s.id ORDER BY first"
    );
    db::connection("sqlite")?
        .query(db::AssertSqlSafe(sql))
        .select_as()
        .await
}

/// Lo último de cada chat, activo o archivado, en una sola consulta.
pub async fn last(archived: bool) -> laravel::Result<Vec<(i64, Last)>> {
    #[derive(FromRow)]
    struct Row {
        station_id: i64,
        id: i64,
        kind: String,
        author: String,
        body: Option<String>,
        created_at: DateTime,
    }
    let sql = format!(
        "SELECT e.station_id, e.id, e.kind, e.author, substr(coalesce(e.title, e.text), 1, 400) AS body, e.created_at \
         FROM stations s CROSS JOIN events e WHERE e.id = s.last_event_id AND s.archived_at IS {}",
        if archived { "NOT NULL" } else { "NULL" }
    );
    let rows: Vec<Row> = db::connection("sqlite")?
        .query(db::AssertSqlSafe(sql))
        .select_as()
        .await?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let last = Last {
                id: row.id,
                kind: row.kind,
                author: row.author,
                excerpt: excerpt(row.body.as_deref().unwrap_or_default(), None),
                at: row.created_at,
            };

            (row.station_id, last)
        })
        .collect())
}

/// Hasta 120 letras en un renglón. Con `word`, la parte donde aparece.
pub fn excerpt(text: &str, word: Option<&str>) -> String {
    let line: Vec<char> = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().collect();
    if line.len() <= EXCERPT {
        return line.into_iter().collect();
    }
    let lower = |chars: &[char]| -> Vec<char> { chars.iter().map(char::to_ascii_lowercase).collect() };
    let at = word
        .map(|word| lower(&word.chars().collect::<Vec<_>>()))
        .filter(|word| !word.is_empty())
        .and_then(|word| lower(&line).windows(word.len()).position(|part| part == word))
        .unwrap_or(0);
    let from = at.saturating_sub(40).min(line.len() - (EXCERPT - 2));
    let to = (from + EXCERPT - 2).min(line.len());
    let mut out = String::new();
    if from > 0 {
        out.push('…');
    }
    out.extend(&line[from..to]);
    if to < line.len() {
        out.push('…');
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_resumen_no_pasa_de_120_letras_y_muestra_la_palabra() {
        assert_eq!(excerpt("uno\n dos", None), "uno dos");
        let largo = format!("{} Pagos {}", "a".repeat(300), "b".repeat(300));
        for word in [None, Some("pagos"), Some("nada")] {
            assert!(excerpt(&largo, word).chars().count() <= 120);
        }
        assert!(excerpt(&largo, Some("pagos")).contains("Pagos"));
        let final_ = format!("{} fin", "ñ".repeat(300));
        assert!(excerpt(&final_, Some("fin")).ends_with("fin"));
    }
}
