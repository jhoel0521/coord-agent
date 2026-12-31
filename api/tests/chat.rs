//! El chat de cada agente: historial, mensajes, tareas, archivados, búsqueda y sus avisos.
use std::sync::{Arc, Mutex};

use app::coord::events::{self, New};
use app::coord::notifier::PushGateway;
use app::coord::settings;
use app::models::{Card, Decision, Host, Lease, PushSubscription, Station};
use app::testing::{agente, esperar_avisos, muestra, pc, puesto, sesion, who};
use laravel::db::{self, col};
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};

/// Las 12:00, con una PC (`tok`) y el puesto `api`.
async fn preparar(app: &Application) -> laravel::Result<Station> {
    app.travel_to("2026-12-23T12:00:00Z".parse::<Timestamp>().expect("hora"));
    let host = pc("tok").await?;

    puesto(host.id, "api").await
}

async fn leer(app: &Application, ruta: &str) -> laravel::Result<TestResponse> {
    Ok(app.get(format!("/api/ui/{ruta}")).with_session(sesion().await?).await)
}

async fn mandar(app: &Application, ruta: &str, body: Value) -> laravel::Result<TestResponse> {
    Ok(app
        .post(format!("/api/ui/{ruta}"))
        .with_session(sesion().await?)
        .json(body)
        .await)
}

async fn mensaje(app: &Application, chat: i64, text: &str) -> laravel::Result<i64> {
    let respuesta = mandar(
        app,
        &format!("chats/{chat}/messages"),
        json!({ "kind": "message", "text": text, "client_id": text }),
    )
    .await?;
    respuesta.assert_created();

    Ok(respuesta.json()["id"].as_i64().expect("id"))
}

async fn tarea(app: &Application, chat: i64, title: &str) -> laravel::Result<i64> {
    let respuesta = mandar(
        app,
        &format!("chats/{chat}/messages"),
        json!({ "kind": "task", "title": title, "text": "Detalle\nen dos", "client_id": title }),
    )
    .await?;
    respuesta.assert_created();

    Ok(respuesta.json()["id"].as_i64().expect("id"))
}

fn tarjeta(key: &str, col: &str) -> Value {
    json!({ "key": key, "col": col, "important": false, "title": format!("Tarea {key}") })
}

async fn reportar(app: &Application, cards: Value, mas: Value) -> TestResponse {
    let mut body =
        json!({ "who": who("api"), "status": "working", "done": 1, "total": 3, "cards": cards, "host": muestra() });
    for (campo, valor) in mas.as_object().expect("un objeto") {
        body[campo] = valor.clone();
    }

    agente(app, "report", "tok", body).await
}

async fn decir(app: &Application, mas: Value) -> TestResponse {
    let mut body = json!({ "who": who("api"), "text": "Listo", "client_id": "c1" });
    for (campo, valor) in mas.as_object().expect("un objeto") {
        body[campo] = valor.clone();
    }

    agente(app, "messages", "tok", body).await
}

async fn hechos(app: &Application, chat: i64) -> laravel::Result<Vec<Value>> {
    let pagina = leer(app, &format!("chats/{chat}/events")).await?;
    pagina.assert_ok();

    Ok(pagina.json()["events"].as_array().expect("hechos").clone())
}

fn tipos(hechos: &[Value]) -> Vec<&str> {
    hechos.iter().map(|h| h["kind"].as_str().unwrap_or_default()).collect()
}

async fn tablero(app: &Application) -> laravel::Result<Value> {
    Ok(leer(app, "board").await?.json())
}

#[laravel::test]
async fn un_reporte_anota_lo_que_cambio_y_repetido_nada(app: Application) -> laravel::Result<()> {
    let station = preparar(&app).await?;
    let cards = json!([tarjeta("a", "doing"), tarjeta("b", "todo"), tarjeta("c", "done")]);
    reportar(&app, cards.clone(), json!({ "note": "Voy bien" }))
        .await
        .assert_ok();
    let antes = hechos(&app, station.id).await?;
    assert_eq!(tipos(&antes), ["card_started", "card_done", "note"]);
    assert_eq!(antes[0]["title"], "Tarea a");
    assert_eq!(antes[0]["data"]["important"], false);

    reportar(&app, cards, json!({ "note": "Voy bien" })).await.assert_ok();
    assert_eq!(hechos(&app, station.id).await?.len(), 3);

    // Terminar, volverse importante sin moverse y bloquearse con otra nota.
    let mut importante = tarjeta("b", "todo");
    importante["important"] = true.into();
    reportar(
        &app,
        json!([tarjeta("a", "done"), importante]),
        json!({ "status": "blocked", "note": "Falta la clave" }),
    )
    .await
    .assert_ok();
    let despues = hechos(&app, station.id).await?;
    assert_eq!(tipos(&despues[3..]), ["card_done", "card_important", "blocked"]);
    assert_eq!(despues[5]["text"], "Falta la clave");
    // Sigue bloqueado con otra nota: es una nota.
    reportar(&app, json!([]), json!({ "status": "blocked", "note": "Ya la pedí" }))
        .await
        .assert_ok();
    let despues = hechos(&app, station.id).await?;
    assert_eq!(tipos(&despues[6..]), ["note"]);
    // Lo que salió del tablero sigue en el historial.
    assert_eq!(Card::query().filter(Card::key.eq("a")).count().await?, 0);
    assert_eq!(despues[0]["title"], "Tarea a");

    Ok(())
}

#[laravel::test]
async fn pregunta_respuesta_y_resultado_quedan_aunque_se_reemplace(app: Application) -> laravel::Result<()> {
    let station = preparar(&app).await?;
    let pregunta = |question: &str| {
        json!({ "who": who("api"), "key": "k", "question": question, "context": "x",
            "options": [{ "label": "Sí", "recommended": true }], "urgent": true })
    };
    agente(&app, "decisions", "tok", pregunta("¿Uno?"))
        .await
        .assert_created();
    agente(&app, "decisions", "tok", pregunta("¿Uno?"))
        .await
        .assert_created();
    let id = Decision::query().first().await?.expect("la pregunta").id;
    for _ in 0..2 {
        mandar(&app, &format!("decisions/{id}/answer"), json!({ "answer": "Sí\nHoy" }))
            .await?
            .assert_ok();
    }
    agente(&app, "decisions", "tok", pregunta("¿Dos?"))
        .await
        .assert_created();
    let nueva = Decision::query().first().await?.expect("la pregunta");
    agente(
        &app,
        &format!("decisions/{}/applied", nueva.id),
        "tok",
        json!({ "who": who("api"), "result": "Ya no hace falta", "answered_at": null }),
    )
    .await
    .assert_ok();

    let todo = hechos(&app, station.id).await?;
    assert_eq!(tipos(&todo), ["question", "answer", "question", "applied"]);
    assert_eq!(todo[0]["data"]["options"][0]["label"], "Sí");
    assert_eq!(
        (&todo[0]["data"]["urgent"], &todo[0]["data"]["multiple"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(
        (&todo[1]["text"], &todo[1]["reply_to"]),
        (&json!("Sí\nHoy"), &todo[0]["id"])
    );
    assert_eq!(todo[1]["author"], "person");
    assert_eq!(
        (&todo[3]["data"]["closed"], &todo[3]["reply_to"]),
        (&json!(true), &todo[2]["id"])
    );
    let decisiones = tablero(&app).await?;
    assert_eq!(decisiones["decisions"][0]["event_id"], todo[2]["id"]);

    Ok(())
}

#[laravel::test]
async fn una_prueba_cortada_queda_en_el_chat(app: Application) -> laravel::Result<()> {
    let station = preparar(&app).await?;
    let ahora = app::coord::fecha::ahora();
    let lease = create!(Lease {
        host_id: station.host_id,
        station_id: station.id,
        label: "e2e",
        ram_mb: 1024,
        status: "running",
        ttl_seconds: 60,
        expires_at: ahora + 1.minute(),
        started_at: ahora,
    })
    .await?;
    for _ in 0..2 {
        agente(
            &app,
            &format!("leases/{}/end", lease.id),
            "tok",
            json!({ "outcome": "killed", "peak_mb": 2048 }),
        )
        .await
        .assert_ok();
    }
    let todo = hechos(&app, station.id).await?;
    assert_eq!(tipos(&todo), ["test_killed"]);
    assert_eq!(
        (&todo[0]["author"], &todo[0]["title"]),
        (&json!("system"), &json!("e2e"))
    );
    assert_eq!(todo[0]["data"], json!({ "lease_id": lease.id, "host": "PC-tok" }));
    reportar(&app, json!([tarjeta("a", "doing")]), json!({}))
        .await
        .assert_ok();
    let datos = tablero(&app).await?;
    let cards = datos["cards"].as_array().expect("tarjetas");
    let cortada = cards.iter().find(|c| c["killed"] == true).expect("la cortada");
    assert_eq!((cards.len(), &cortada["event_id"]), (2, &todo[0]["id"]));

    Ok(())
}

#[laravel::test]
async fn leer_una_tarjeta_y_leer_el_chat_son_cosas_aparte(app: Application) -> laravel::Result<()> {
    let station = preparar(&app).await?;
    let mut card = tarjeta("a", "done");
    card["important"] = true.into();
    reportar(&app, json!([card]), json!({})).await.assert_ok();
    let fila = Card::query().first().await?.expect("la tarjeta");
    let hecho = fila.event_id.expect("su hecho");

    let respuesta = mandar(&app, &format!("chats/{}/read", station.id), json!({ "up_to": hecho })).await?;
    respuesta.assert_ok().assert_exact_json(json!({ "unread": 0 }));
    assert!(Card::find_or_fail(fila.id).await?.read_at.is_none());

    for (read, esperados) in [(true, 2), (true, 2), (false, 3), (false, 3)] {
        mandar(&app, "cards/read", json!({ "ids": [fila.id, 999], "read": read }))
            .await?
            .assert_ok();
        assert_eq!(hechos(&app, station.id).await?.len(), esperados);
    }
    let todo = hechos(&app, station.id).await?;
    assert_eq!(tipos(&todo), ["card_done", "card_read", "card_unread"]);
    assert_eq!(
        (&todo[1]["reply_to"], &todo[1]["title"]),
        (&json!(hecho), &json!("Tarea a"))
    );
    assert_eq!(Card::find_or_fail(fila.id).await?.event_id, Some(hecho));

    Ok(())
}

#[laravel::test]
async fn un_mensaje_va_y_vuelve(app: Application) -> laravel::Result<()> {
    let station = preparar(&app).await?;
    let ruta = format!("chats/{}/messages", station.id);
    let body = json!({ "kind": "message", "text": "uno\ndos\ntres", "client_id": "p1" });
    let primero = mandar(&app, &ruta, body.clone()).await?;
    primero.assert_created();
    let id = primero.json()["id"].as_i64().expect("id");
    let repetido = mandar(&app, &ruta, body).await?;
    repetido.assert_ok();
    assert_eq!(repetido.json(), primero.json());

    // Llega por las tres órdenes hasta que `coord` confirma.
    let esperado = json!([{ "id": id, "kind": "message", "title": null, "text": "uno\ndos\ntres",
        "reply_to": null, "at": "2026-12-23T12:00:00.000000Z" }]);
    let reporte = reportar(&app, json!([]), json!({})).await;
    assert_eq!(reporte.json()["inbox"], esperado);
    let inicio = agente(
        &app,
        "start",
        "tok",
        json!({ "who": who("api"), "project": "demo-app", "goal": "MVP", "take": false, "host": muestra() }),
    )
    .await;
    assert_eq!(inicio.json()["inbox"], esperado);
    let visto = |ids: Value| agente(&app, "inbox/seen", "tok", json!({ "who": who("api"), "ids": ids }));
    visto(json!([999])).await.assert_ok();
    let respuestas = agente(&app, "answers", "tok", json!({ "who": who("api") })).await;
    assert_eq!(respuestas.json()["inbox"], esperado);
    assert_eq!(hechos(&app, station.id).await?[0]["delivered_at"], Value::Null);
    visto(json!([id])).await.assert_ok();
    let respuestas = agente(&app, "answers", "tok", json!({ "who": who("api") })).await;
    assert_eq!(respuestas.json()["inbox"], json!([]));

    // Los recibos llegan con lo nuevo, sin volver a pedir lo viejo.
    let nuevo = leer(&app, &format!("chats/{}/events?after={id}", station.id))
        .await?
        .json();
    assert_eq!(nuevo["events"], json!([]));
    assert_eq!(nuevo["receipts"][0]["delivered_at"], "2026-12-23T12:00:00.000000Z");
    assert_eq!(nuevo["receipts"][0]["answered_at"], Value::Null);

    let contesta = json!({ "text": "Falta\r\nuna\nparte", "reply_to": id });
    let primero = decir(&app, contesta.clone()).await;
    primero.assert_created();
    let repetido = decir(&app, contesta).await;
    repetido.assert_ok();
    assert_eq!(repetido.json(), primero.json());
    let todo = hechos(&app, station.id).await?;
    assert_eq!((todo.len(), &todo[1]["text"]), (2, &json!("Falta\nuna\nparte")));
    assert_eq!(
        (&todo[1]["author"], &todo[1]["reply_to"]),
        (&json!("agent"), &json!(id))
    );
    assert_ne!(todo[0]["answered_at"], Value::Null);

    // En el tablero, hasta que la persona lee.
    let datos = tablero(&app).await?;
    assert_eq!(datos["stations"][0]["unread"], 1);
    assert_eq!(datos["stations"][0]["last_event"]["excerpt"], "Falta una parte");
    assert_eq!(datos["messages"][0]["id"], todo[1]["id"]);
    mandar(
        &app,
        &format!("chats/{}/read", station.id),
        json!({ "up_to": todo[1]["id"] }),
    )
    .await?
    .assert_ok();
    // Y no retrocede.
    mandar(&app, &format!("chats/{}/read", station.id), json!({ "up_to": id }))
        .await?
        .assert_exact_json(json!({ "unread": 0 }));
    assert_eq!(tablero(&app).await?["messages"], json!([]));

    Ok(())
}

#[laravel::test]
async fn mensajes_que_no_valen(app: Application) -> laravel::Result<()> {
    let station = preparar(&app).await?;
    let otro = puesto(station.host_id, "web").await?;
    let ajeno = mensaje(&app, otro.id, "hola").await?;
    let nota = events::add(
        station.id,
        New {
            kind: "note",
            author: "agent",
            ..New::default()
        },
    )
    .await?;
    for (body, campo) in [
        (json!({ "kind": "message", "client_id": "x" }), "text"),
        (json!({ "kind": "message", "text": "a" }), "client_id"),
        (json!({ "kind": "task", "text": "a", "client_id": "x" }), "title"),
        (json!({ "kind": "otra", "text": "a", "client_id": "x" }), "kind"),
        (
            json!({ "kind": "message", "text": "a", "client_id": "x", "reply_to": ajeno }),
            "reply_to",
        ),
        (
            json!({ "kind": "message", "text": "a".repeat(4001), "client_id": "x" }),
            "text",
        ),
    ] {
        let respuesta = mandar(&app, &format!("chats/{}/messages", station.id), body).await?;
        respuesta.assert_status(422);
        assert!(
            respuesta.json()["message"].as_str().unwrap_or_default().contains(campo),
            "{campo}"
        );
    }
    // Un agente solo contesta mensajes o tareas de su chat, y no escribe en el de otra PC.
    for reply_to in [ajeno, nota, 999] {
        decir(&app, json!({ "reply_to": reply_to })).await.assert_status(422);
    }
    pc("otra").await?;
    agente(
        &app,
        "messages",
        "otra",
        json!({ "who": who("api"), "text": "x", "client_id": "z" }),
    )
    .await
    .assert_not_found();
    decir(
        &app,
        json!({ "who": { "root": "/demo-app", "section": "api", "session": "s2" } }),
    )
    .await
    .assert_status(409);
    assert_eq!(tipos(&hechos(&app, station.id).await?), ["note"]);
    for ruta in ["chats/x/events", "chats/999/events"] {
        leer(&app, ruta).await?.assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn sesenta_mensajes_por_hora(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    for n in 1..=60 {
        decir(&app, json!({ "client_id": format!("m{n}") }))
            .await
            .assert_created();
    }
    let tope = decir(&app, json!({ "client_id": "m61" })).await;
    tope.assert_status(429);
    assert!(
        tope.json()["message"]
            .as_str()
            .unwrap_or_default()
            .contains("60 mensajes")
    );
    // Un reintento no gasta ni choca.
    decir(&app, json!({ "client_id": "m60" })).await.assert_ok();
    app.travel_to("2026-12-23T13:00:01Z".parse::<Timestamp>().expect("hora"));
    decir(&app, json!({ "client_id": "m61" })).await.assert_created();

    Ok(())
}

#[laravel::test]
async fn una_tarea_asignada_se_toma_sin_repetirse(app: Application) -> laravel::Result<()> {
    let station = preparar(&app).await?;
    let id = tarea(&app, station.id, "Corregir el inicio").await?;
    // Un reporte que no la nombra no la borra.
    let reporte = reportar(&app, json!([tarjeta("a", "doing")]), json!({})).await;
    reporte.assert_ok();
    assert_eq!(reporte.json()["inbox"][0]["title"], "Corregir el inicio");
    let datos = tablero(&app).await?;
    let sin_tomar = datos["cards"].as_array().expect("tarjetas").last().expect("una");
    assert_eq!(
        (
            &sin_tomar["assigned"],
            &sin_tomar["col"],
            &sin_tomar["event_id"],
            &sin_tomar["summary"]
        ),
        (&json!(true), &json!("todo"), &json!(id), &json!("Detalle\nen dos"))
    );

    let mut toma = tarjeta("inicio", "doing");
    toma["task"] = id.into();
    for _ in 0..2 {
        reportar(&app, json!([toma]), json!({})).await.assert_ok();
    }
    let cards = Card::query().get().await?;
    assert_eq!(cards.len(), 1);
    assert_eq!(
        (cards[0].key.as_str(), cards[0].assigned, cards[0].task_event_id),
        ("inicio", false, Some(id))
    );
    let todo = hechos(&app, station.id).await?;
    assert_eq!(tipos(&todo), ["task", "card_started", "card_started"]);
    assert_eq!(todo[2]["reply_to"], id);
    assert!(todo[0]["answered_at"].is_string() && todo[0]["delivered_at"].is_string());

    // Termina sin repetir el número: sigue unida a la tarea.
    reportar(&app, json!([tarjeta("inicio", "done")]), json!({}))
        .await
        .assert_ok();
    assert_eq!(hechos(&app, station.id).await?[3]["reply_to"], id);

    Ok(())
}

#[laravel::test]
async fn el_recorte_no_borra_una_tarea_sin_tomar(app: Application) -> laravel::Result<()> {
    let station = preparar(&app).await?;
    let id = tarea(&app, station.id, "Una").await?;
    db::connection("sqlite")?
        .query(
            "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < 110) \
             INSERT INTO cards (station_id, key, col, important, title, dropped) \
             SELECT 1, 'vieja-' || x, 'done', 1, 'Vieja', 1 FROM n",
        )
        .statement()
        .await?;
    reportar(&app, json!([]), json!({})).await.assert_ok();
    let quedan = Card::query().get().await?;
    assert_eq!(quedan.iter().filter(|c| c.dropped).count(), 100);
    assert!(quedan.iter().any(|c| c.assigned && c.event_id == Some(id)));

    Ok(())
}

#[laravel::test]
async fn tareas_que_no_se_pueden_tomar_y_rechazo(app: Application) -> laravel::Result<()> {
    let station = preparar(&app).await?;
    let otro = puesto(station.host_id, "web").await?;
    let (id, ajena) = (
        tarea(&app, station.id, "Una").await?,
        tarea(&app, otro.id, "Otra").await?,
    );
    let suelto = mensaje(&app, station.id, "hola").await?;
    let con = |key: &str, task: i64| {
        let mut card = tarjeta(key, "doing");
        card["task"] = task.into();
        card
    };
    let reservada = reportar(&app, json!([tarjeta("task-7", "doing")]), json!({})).await;
    reservada.assert_status(422);
    assert!(
        reservada.json()["message"]
            .as_str()
            .unwrap_or_default()
            .contains("reservada")
    );
    for cards in [
        json!([con("a", ajena)]),
        json!([con("a", suelto)]),
        json!([con("a", 999)]),
        json!([con("a", id), con("b", id)]),
    ] {
        reportar(&app, cards, json!({})).await.assert_status(422);
    }
    reportar(&app, json!([con("a", id)]), json!({})).await.assert_ok();
    reportar(&app, json!([tarjeta("a", "doing"), con("b", id)]), json!({}))
        .await
        .assert_status(422);
    let rechazar = |id: i64| {
        agente(
            &app,
            &format!("tasks/{id}/decline"),
            "tok",
            json!({ "who": who("api"), "reason": "No\nes mía" }),
        )
    };
    rechazar(id).await.assert_status(409);
    rechazar(ajena).await.assert_not_found();
    rechazar(suelto).await.assert_not_found();

    let dos = tarea(&app, station.id, "Dos").await?;
    rechazar(dos).await.assert_ok();
    rechazar(dos).await.assert_status(409);
    reportar(&app, json!([con("c", dos)]), json!({}))
        .await
        .assert_status(422);
    let todo = hechos(&app, station.id).await?;
    let ultimo = todo.last().expect("uno");
    assert_eq!(
        (&ultimo["kind"], &ultimo["text"], &ultimo["reply_to"]),
        (&json!("task_declined"), &json!("No\nes mía"), &json!(dos))
    );
    assert_eq!(Card::query().filter(Card::station_id.eq(station.id)).count().await?, 1);
    let asignada = todo.iter().find(|h| h["id"] == dos).expect("la tarea");
    assert!(asignada["answered_at"].is_string());

    Ok(())
}

#[laravel::test]
async fn archivar_conserva_el_chat_y_otra_sesion_lo_retoma(app: Application) -> laravel::Result<()> {
    let station = preparar(&app).await?;
    let mut card = tarjeta("a", "done");
    card["important"] = true.into();
    let pregunta = json!({ "key": "k", "question": "¿Sí?", "options": [] });
    reportar(&app, json!([card]), json!({ "decisions": [pregunta] }))
        .await
        .assert_ok();
    let id = mensaje(&app, station.id, "hola").await?;
    let decision = Decision::query().first().await?.expect("la pregunta").id;
    app.delete(format!("/api/ui/stations/{}", station.id))
        .with_session(sesion().await?)
        .await
        .assert_ok();

    let datos = tablero(&app).await?;
    for lista in ["stations", "cards", "decisions", "messages"] {
        assert_eq!(datos[lista], json!([]), "{lista}");
    }
    assert_eq!(datos["updated_at"], Value::Null);
    let archivados = leer(&app, "chats/archived").await?.json();
    assert_eq!(archivados["chats"][0]["id"], station.id);
    assert_eq!(archivados["chats"][0]["last_event"]["excerpt"], "hola");
    let pagina = leer(&app, &format!("chats/{}/events", station.id)).await?.json();
    assert!(pagina["chat"]["archived_at"].is_string());
    let ruta = format!("chats/{}/messages", station.id);
    mandar(&app, &ruta, json!({ "kind": "message", "text": "x", "client_id": "x" }))
        .await?
        .assert_status(409);
    mandar(&app, &format!("decisions/{decision}/answer"), json!({ "answer": "Sí" }))
        .await?
        .assert_status(409);
    agente(&app, "answers", "tok", json!({ "who": who("api") }))
        .await
        .assert_not_found();
    let estado = app.get("/api/v1/status").token("tok").await;
    assert_eq!(estado.json()["stations"], json!([]));

    // Otra sesión lo retoma sin que figure ocupado.
    let inicio = agente(
        &app,
        "start",
        "tok",
        json!({ "who": { "root": "/demo-app", "section": "api", "session": "s2" }, "project": "demo-app", "take": false, "host": muestra() }),
    )
    .await;
    inicio.assert_ok();
    assert_eq!(
        (&inicio.json()["station"]["id"], &inicio.json()["inbox"][0]["id"]),
        (&json!(station.id), &json!(id))
    );
    let datos = tablero(&app).await?;
    assert_eq!(datos["decisions"][0]["id"], decision);
    assert_eq!(leer(&app, "chats/archived").await?.json()["chats"], json!([]));

    Ok(())
}

#[laravel::test]
async fn aprobar_otra_vez_una_pc_oculta_la_muestra(app: Application) -> laravel::Result<()> {
    let station = preparar(&app).await?;
    db::table("credentials").delete().await?;
    app.delete(format!("/api/ui/stations/{}", station.id))
        .with_session(sesion().await?)
        .await
        .assert_ok();
    assert!(Host::find_or_fail(station.host_id).await?.hidden_at.is_some());
    let pedido = app
        .post("/api/v1/login")
        .json(json!({ "machine_id": "id-tok", "host_name": "PC-tok", "os": "linux", "tool": "claude-code" }))
        .await
        .json();
    let codigo = pedido["user_code"].as_str().expect("código").to_owned();
    mandar(&app, &format!("logins/{codigo}"), json!({ "approve": true }))
        .await?
        .assert_ok();
    app.post("/api/v1/login/token")
        .json(json!({ "device_code": pedido["device_code"] }))
        .await
        .assert_ok();
    assert!(Host::find_or_fail(station.host_id).await?.hidden_at.is_none());

    Ok(())
}

#[laravel::test]
async fn el_historial_se_pide_por_partes(app: Application) -> laravel::Result<()> {
    let station = preparar(&app).await?;
    let mut ids = Vec::new();
    for n in 0..120 {
        let new = New {
            kind: "note",
            author: "agent",
            text: Some(format!("nota {n}")),
            ..New::default()
        };
        ids.push(events::add(station.id, new).await?);
    }
    let otro = puesto(station.host_id, "web").await?;
    let ajeno = events::add(
        otro.id,
        New {
            kind: "note",
            author: "agent",
            ..New::default()
        },
    )
    .await?;
    let pedir = async |consulta: String| -> laravel::Result<(Vec<i64>, bool, bool)> {
        let pagina = leer(&app, &format!("chats/{}/events{consulta}", station.id)).await?;
        pagina.assert_ok();
        let pagina = pagina.json();
        let ids = pagina["events"]
            .as_array()
            .expect("hechos")
            .iter()
            .filter_map(|h| h["id"].as_i64())
            .collect();

        Ok((ids, pagina["has_older"] == true, pagina["has_newer"] == true))
    };
    assert_eq!(pedir(String::new()).await?, (ids[70..].to_vec(), true, false));
    assert_eq!(
        pedir(format!("?before={}", ids[70])).await?,
        (ids[20..70].to_vec(), true, true)
    );
    assert_eq!(
        pedir(format!("?before={}", ids[20])).await?,
        (ids[..20].to_vec(), false, true)
    );
    assert_eq!(
        pedir(format!("?after={}", ids[10])).await?,
        (ids[11..61].to_vec(), true, true)
    );
    assert_eq!(pedir(format!("?after={}", ids[119])).await?, (vec![], true, false));
    assert_eq!(pedir("?after=0".into()).await?, (ids[..50].to_vec(), false, true));
    assert_eq!(
        pedir(format!("?around={}", ids[60])).await?,
        (ids[35..85].to_vec(), true, true)
    );
    assert_eq!(
        pedir(format!("?around={}", ids[0])).await?,
        (ids[..25].to_vec(), false, true)
    );
    for mala in [
        format!("?around={ajeno}"),
        "?after=x".into(),
        "?before=5&after=1".into(),
    ] {
        leer(&app, &format!("chats/{}/events{mala}", station.id))
            .await?
            .assert_status(422);
    }
    mandar(&app, &format!("chats/{}/read", station.id), json!({ "up_to": ajeno }))
        .await?
        .assert_status(422);

    Ok(())
}

#[laravel::test]
async fn buscar_en_todos_los_chats(app: Application) -> laravel::Result<()> {
    let station = preparar(&app).await?;
    let otro = puesto(station.host_id, "web").await?;
    let uno = mensaje(&app, station.id, "Revise los Pagos 100% listos").await?;
    let dos = tarea(&app, otro.id, "Pagos_viejos").await?;
    mensaje(&app, otro.id, "una barra \\ aquí").await?;
    app.delete(format!("/api/ui/stations/{}", otro.id))
        .with_session(sesion().await?)
        .await
        .assert_ok();
    let buscar = async |q: &str| -> laravel::Result<Vec<Value>> {
        let respuesta = leer(&app, &format!("search?q={q}")).await?;
        respuesta.assert_ok();

        Ok(respuesta.json()["results"].as_array().expect("lista").clone())
    };
    let halladas = buscar("pagos").await?;
    assert_eq!(
        halladas.iter().map(|r| r["event_id"].as_i64()).collect::<Vec<_>>(),
        [Some(dos), Some(uno)]
    );
    assert_eq!(
        (&halladas[0]["archived"], &halladas[1]["archived"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(
        (&halladas[1]["host"], &halladas[1]["excerpt"]),
        (&json!("PC-tok"), &json!("Revise los Pagos 100% listos"))
    );
    for (q, cuantas) in [
        ("0%25", 1),
        ("s_v", 1),
        ("%25%25", 0),
        ("a+%5C", 1),
        ("Detalle", 1),
        ("nada", 0),
    ] {
        assert_eq!(buscar(q).await?.len(), cuantas, "{q}");
    }
    for q in ["", "a", &"a".repeat(101)] {
        leer(&app, &format!("search?q={q}")).await?.assert_status(422);
    }

    Ok(())
}

/// Las consultas de cada espera tienen que usar su índice y no recorrer el historial.
#[laravel::test]
async fn la_espera_usa_su_indice(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    let plan = db::connection("sqlite")?
        .query(
            "EXPLAIN QUERY PLAN SELECT id FROM events WHERE station_id = 1 AND (author = 'person' \
             AND kind IN ('message', 'task') AND delivered_at IS NULL) ORDER BY id LIMIT 50",
        )
        .select()
        .await?;
    let detalle: String = plan[0].try_get("detail")?;
    assert!(detalle.contains("events_inbox"), "{detalle}");

    Ok(())
}

fn con_avisos(app: &Application) -> Arc<Mutex<Vec<Value>>> {
    let enviados = Arc::new(Mutex::new(Vec::new()));
    let anotar = enviados.clone();
    app.swap(PushGateway::fake(move |_, aviso, _| {
        anotar
            .lock()
            .expect("avisos")
            .push(serde_json::from_str(aviso).expect("JSON"));

        Ok(201)
    }));

    enviados
}

async fn celular() -> laravel::Result<()> {
    create!(PushSubscription {
        endpoint: "https://tablero.example/push/1",
        p256dh: "p",
        auth: "a"
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn un_mensaje_avisa_salvo_con_el_chat_a_la_vista(app: Application) -> laravel::Result<()> {
    let enviados = con_avisos(&app);
    let station = preparar(&app).await?;
    celular().await?;
    let respuesta = decir(&app, json!({ "text": "Ya está" })).await;
    let id = respuesta.json()["id"].as_i64().expect("id");
    esperar_avisos(&app).await;
    assert_eq!(
        std::mem::take(&mut *enviados.lock().expect("avisos")),
        [
            json!({ "title": "api · demo-app", "body": "Ya está", "url": "/?tab=tablero",
            "tag": format!("chat-{}", station.id), "path": format!("/chats/{}?en={id}", station.id) })
        ]
    );

    // Con el chat a la vista calla sus mensajes, pero no una pregunta. Una tarea común nunca avisa.
    hechos(&app, station.id).await?;
    decir(&app, json!({ "client_id": "c2" })).await.assert_created();
    reportar(&app, json!([tarjeta("a", "done")]), json!({}))
        .await
        .assert_ok();
    esperar_avisos(&app).await;
    assert!(enviados.lock().expect("avisos").is_empty());
    let pregunta = json!({ "who": who("api"), "key": "k", "question": "¿Sí?", "options": [] });
    agente(&app, "decisions", "tok", pregunta).await.assert_created();
    esperar_avisos(&app).await;
    let decision = Decision::query().first().await?.expect("la pregunta");
    assert_eq!(
        enviados.lock().expect("avisos")[0]["path"],
        format!("/chats/{}?en={}", station.id, decision.event_id.expect("su hecho"))
    );

    // Pasados 15 segundos sin mirar, avisa otra vez.
    app.travel_to("2026-12-23T12:00:16Z".parse::<Timestamp>().expect("hora"));
    decir(&app, json!({ "client_id": "c3" })).await.assert_created();
    esperar_avisos(&app).await;
    assert_eq!(enviados.lock().expect("avisos").len(), 2);

    Ok(())
}

#[laravel::test]
async fn al_volver_un_resumen_cuenta_los_mensajes(app: Application) -> laravel::Result<()> {
    let enviados = con_avisos(&app);
    let station = preparar(&app).await?;
    puesto(station.host_id, "web").await?;
    celular().await?;
    settings::put("mode", json!("away")).await?;
    decir(&app, json!({ "text": "Primero" })).await.assert_created();
    agente(
        &app,
        "messages",
        "tok",
        json!({ "who": who("web"), "text": "Segundo", "client_id": "w" }),
    )
    .await
    .assert_created();
    let pregunta = json!({ "who": who("api"), "key": "k", "question": "¿Sí?", "options": [] });
    agente(&app, "decisions", "tok", pregunta).await.assert_created();
    esperar_avisos(&app).await;
    assert!(enviados.lock().expect("avisos").is_empty());

    settings::put("mode", json!("available")).await?;
    reportar(&app, json!([]), json!({})).await.assert_ok();
    esperar_avisos(&app).await;
    let enviados = enviados.lock().expect("avisos").clone();
    assert_eq!(enviados.len(), 1);
    assert_eq!(
        enviados[0]["title"],
        "1 decisión espera su respuesta y 2 mensajes sin leer"
    );
    assert_eq!(
        (&enviados[0]["path"], &enviados[0]["url"]),
        (&json!("/"), &json!("/?tab=decisiones"))
    );

    Ok(())
}

#[laravel::test]
async fn lo_no_leido_se_cuenta_hasta_cien(app: Application) -> laravel::Result<()> {
    let station = preparar(&app).await?;
    db::connection("sqlite")?
        .query(
            "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < 130) \
             INSERT INTO events (station_id, kind, author, text, created_at) \
             SELECT 1, 'message', 'agent', 'm' || x, '2026-12-23 12:00:00' FROM n",
        )
        .statement()
        .await?;
    let datos = tablero(&app).await?;
    assert_eq!(datos["stations"][0]["unread"], 100);
    let mensajes = datos["messages"].as_array().expect("mensajes");
    assert_eq!(
        (mensajes.len(), &mensajes[0]["text"], &mensajes[49]["text"]),
        (50, &json!("m1"), &json!("m50"))
    );
    let ruta = format!("chats/{}/read", station.id);
    mandar(&app, &ruta, json!({ "up_to": 120 }))
        .await?
        .assert_exact_json(json!({ "unread": 10 }));

    Ok(())
}

#[laravel::test]
async fn los_hechos_viven_con_su_chat(app: Application) -> laravel::Result<()> {
    let station = preparar(&app).await?;
    mensaje(&app, station.id, "hola").await?;
    Host::query().filter(Host::id.eq(station.host_id)).delete().await?;
    assert_eq!(
        db::table("events")
            .filter(col("station_id").eq(station.id))
            .count()
            .await?,
        0
    );

    Ok(())
}
