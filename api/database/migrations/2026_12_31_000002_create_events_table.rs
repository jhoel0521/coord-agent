//! La línea de vida de cada agente. Lo que ya estaba vigente se anota con su hora; lo que se había
//! borrado antes no se puede recuperar.
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("events", |t| {
            t.id();
            t.foreign_id("station_id").constrained().cascade_on_delete();
            t.string("kind").length(20);
            t.string("author").length(10); // person, agent o system
            t.string("title").length(120).nullable();
            t.text("text").nullable();
            t.json("data").nullable();
            t.big_integer("reply_to").nullable(); // otro hecho del mismo puesto
            t.string("client_id").length(64).nullable();
            // Solo en los mensajes y tareas de la persona.
            t.timestamp("delivered_at").nullable();
            t.timestamp("answered_at").nullable();
            t.timestamp("created_at");
            t.unique(["station_id", "author", "client_id"]);
            t.index(["station_id", "id"]);
        })
        .await?;
    // Lo que cada `coord wait` pregunta cada 5 segundos.
    tx.query(
        "CREATE INDEX events_inbox ON events (station_id, id) \
         WHERE author = 'person' AND kind IN ('message', 'task') AND delivered_at IS NULL",
    )
    .statement()
    .await?;
    // Lo que el tablero pregunta cada 5 segundos, sin recorrer el historial.
    tx.query(
        "CREATE INDEX events_unread ON events (station_id, id, kind) WHERE author = 'agent' \
         AND kind IN ('message', 'question', 'applied', 'card_done', 'card_important', 'blocked')",
    )
    .statement()
    .await?;

    tx.schema()
        .alter("stations", |t| {
            t.timestamp("archived_at").nullable();
            t.big_integer("read_event_id").nullable();
            t.big_integer("last_event_id").nullable();
        })
        .await?;
    tx.schema()
        .alter("hosts", |t| {
            t.timestamp("hidden_at").nullable();
        })
        .await?;
    tx.schema()
        .alter("cards", |t| {
            t.big_integer("event_id").nullable();
            t.big_integer("task_event_id").nullable();
            // Una tarea que la persona asignó y el agente todavía no tomó.
            t.boolean("assigned").default(false);
        })
        .await?;
    tx.schema()
        .alter("decisions", |t| {
            t.big_integer("event_id").nullable();
        })
        .await?;

    for sql in [FILL, LINK_ANSWERS, LINK_READS, LINK_DECISIONS, LINK_CARDS, FORGET_MARKS, LAST] {
        tx.query(sql).statement().await?;
    }

    Ok(())
}

/// `client_id` lleva por un momento de qué fila salió cada hecho, para poder unirlos.
/// «Leído» deja `applied_at` un año atrás: ahí vale `updated_at`.
const FILL: &str = "
INSERT INTO events (station_id, kind, author, title, text, data, client_id, created_at)
SELECT station_id, kind, author, title, text, data, mark, at FROM (
    SELECT station_id, 'question' AS kind, 'agent' AS author, NULL AS title, question AS text,
        json_object('decision_id', id, 'context', context, 'example', example, 'options', json(options),
            'urgent', json(CASE WHEN urgent THEN 'true' ELSE 'false' END),
            'multiple', json(CASE WHEN multiple THEN 'true' ELSE 'false' END)) AS data,
        'q' || id AS mark, coalesce(created_at, updated_at, CURRENT_TIMESTAMP) AS at, 0 AS step, id AS source
    FROM decisions
    UNION ALL
    SELECT station_id, 'answer', 'person', NULL, answer, json_object('decision_id', id),
        'a' || id, answered_at, 1, id
    FROM decisions WHERE answer IS NOT NULL AND answered_at IS NOT NULL
    UNION ALL
    SELECT station_id, 'applied', 'agent', NULL, result,
        CASE WHEN answered_at IS NULL THEN json_object('decision_id', id, 'closed', json('true'))
            ELSE json_object('decision_id', id) END,
        'r' || id,
        CASE WHEN applied_at < coalesce(answered_at, created_at, applied_at)
            THEN coalesce(updated_at, answered_at, created_at) ELSE applied_at END, 2, id
    FROM decisions WHERE applied_at IS NOT NULL
    UNION ALL
    SELECT station_id, 'test_killed', 'system', title, summary,
        json_object('lease_id', CAST(substr(key, 6) AS INTEGER)),
        'c' || id, coalesce(updated_at, created_at, CURRENT_TIMESTAMP), 0, id
    FROM cards WHERE key GLOB 'kill-[0-9]*'
    UNION ALL
    SELECT station_id, CASE col WHEN 'doing' THEN 'card_started' WHEN 'done' THEN 'card_done' ELSE 'card_important' END,
        'agent', title, summary,
        json_object('section', section, 'eta', eta, 'ref', ref,
            'important', json(CASE WHEN important THEN 'true' ELSE 'false' END)),
        'c' || id, coalesce(updated_at, created_at, CURRENT_TIMESTAMP), 0, id
    FROM cards WHERE key NOT GLOB 'kill-[0-9]*' AND (col != 'todo' OR important)
    UNION ALL
    SELECT station_id, 'card_read', 'person', title, NULL, NULL,
        'l' || id, max(read_at, coalesce(updated_at, read_at)), 1, id
    FROM cards WHERE read_at IS NOT NULL AND (col != 'todo' OR important)
) ORDER BY at, step, source";

const LINK_ANSWERS: &str = "
UPDATE events SET reply_to = (
    SELECT q.id FROM events q WHERE q.station_id = events.station_id AND q.author = 'agent'
        AND q.client_id = 'q' || json_extract(events.data, '$.decision_id'))
WHERE kind IN ('answer', 'applied')";

const LINK_READS: &str = "
UPDATE events SET reply_to = (
    SELECT c.id FROM events c WHERE c.station_id = events.station_id AND c.author IN ('agent', 'system')
        AND c.client_id = 'c' || substr(events.client_id, 2))
WHERE kind = 'card_read'";

const LINK_DECISIONS: &str = "
UPDATE decisions SET event_id = (
    SELECT e.id FROM events e WHERE e.station_id = decisions.station_id AND e.author = 'agent'
        AND e.client_id = 'q' || decisions.id)";

const LINK_CARDS: &str = "
UPDATE cards SET event_id = (
    SELECT e.id FROM events e WHERE e.station_id = cards.station_id AND e.author IN ('agent', 'system')
        AND e.client_id = 'c' || cards.id)";

const FORGET_MARKS: &str = "UPDATE events SET client_id = NULL";

/// Todo queda leído: el primer día no debe llenarse de avisos por lo que ya se vio.
const LAST: &str = "
UPDATE stations SET
    last_event_id = (SELECT max(id) FROM events WHERE station_id = stations.id),
    read_event_id = (SELECT max(id) FROM events WHERE station_id = stations.id)";
