//! Las preguntas: lo de DecisionTest.php y los casos de SecurityTest.php que tocan decisiones.
use app::coord::fecha;
use app::models::{Decision, Host, Station};
use app::testing::{agente, pc, sesion};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Map, Value, json};

const WHO: &str = "api";
const OTRO: &str = "web";

fn quien(seccion: &str, sesion: &str) -> Value {
    json!({ "root": "/demo-app", "section": seccion, "session": sesion })
}

/// La PC `tok` con los dos puestos de DecisionTest: `api` (s1) y `web` (s2).
async fn preparar() -> laravel::Result<Host> {
    let host = pc("tok").await?;
    for (seccion, sesion) in [(WHO, "s1"), (OTRO, "s2")] {
        create!(Station {
            host_id: host.id,
            root: "/demo-app",
            section: seccion,
            project: "demo-app",
            goal: "MVP",
            tool: "claude-code",
            session: sesion,
        })
        .await?;
    }
    Ok(host)
}

fn pregunta(cambios: Value) -> Value {
    let mut q = json!({
        "who": quien(WHO, "s1"), "key": "base", "question": "¿Qué base usamos?", "context": "Hay dos",
        "example": "Como en demo-app", "options": [{ "label": "A", "recommended": true }, { "label": "B" }],
        "urgent": false,
    });
    for (campo, valor) in cambios.as_object().cloned().unwrap_or_default() {
        q[campo] = valor;
    }
    q
}

async fn preguntar(app: &Application, cambios: Value) -> laravel::Result<i64> {
    let respuesta = agente(app, "decisions", "tok", pregunta(cambios)).await;
    respuesta.assert_status(201);

    Ok(respuesta.json()["id"].as_i64().expect("id"))
}

async fn respuestas(app: &Application, who: Value) -> Vec<Value> {
    let respuesta = agente(app, "answers", "tok", json!({ "who": who })).await;
    respuesta.assert_ok();

    respuesta.json()["answers"].as_array().cloned().unwrap_or_default()
}

async fn responder(app: &Application, id: i64, texto: &str) -> laravel::Result<()> {
    let cookie = sesion().await?;
    app.post(format!("/api/ui/decisions/{id}/answer"))
        .json(json!({ "answer": texto }))
        .with_session(&cookie)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn ida_y_vuelta(app: Application) -> laravel::Result<()> {
    preparar().await?;
    let id = preguntar(&app, json!({})).await?;
    assert_eq!(respuestas(&app, quien(WHO, "s1")).await, Vec::<Value>::new());
    responder(&app, id, "Con mis palabras").await?;

    let contestadas = respuestas(&app, quien(WHO, "s1")).await;
    let primera = &contestadas[0];
    assert_eq!(
        (
            primera["id"].as_i64(),
            primera["key"].as_str(),
            primera["answer"].as_str()
        ),
        (Some(id), Some("base"), Some("Con mis palabras"))
    );
    let visto = primera["answered_at"].clone();

    let aplicar = |visto: Value| json!({ "who": quien(WHO, "s1"), "result": "Queda así: A", "answered_at": visto });
    agente(&app, &format!("decisions/{id}/applied"), "tok", aplicar(visto.clone()))
        .await
        .assert_ok();
    // Reintento tras perder la respuesta.
    agente(&app, &format!("decisions/{id}/applied"), "tok", aplicar(visto.clone()))
        .await
        .assert_ok();
    assert_eq!(respuestas(&app, quien(WHO, "s1")).await, Vec::<Value>::new());
    assert_eq!(
        Decision::find(id).await?.and_then(|d| d.result).as_deref(),
        Some("Queda así: A")
    );

    let cambio = app
        .post(format!("/api/ui/decisions/{id}/answer"))
        .json(json!({ "answer": "B" }))
        .with_session(&sesion().await?)
        .await;
    cambio.assert_status(409);
    assert_eq!(
        Decision::find(id).await?.and_then(|d| d.answer).as_deref(),
        Some("Con mis palabras")
    );

    Ok(())
}

#[laravel::test]
async fn un_agente_no_puede_responder(app: Application) -> laravel::Result<()> {
    preparar().await?;
    let id = preguntar(&app, json!({})).await?;
    app.post(format!("/api/ui/decisions/{id}/answer"))
        .json(json!({ "answer": "A" }))
        .token("tok")
        .await
        .assert_status(403);
    assert!(Decision::find(id).await?.expect("la pregunta").answer.is_none());

    Ok(())
}

#[laravel::test]
async fn otro_puesto_no_la_ve_ni_la_aplica(app: Application) -> laravel::Result<()> {
    preparar().await?;
    let id = preguntar(&app, json!({})).await?;
    responder(&app, id, "A").await?;
    let visto = respuestas(&app, quien(WHO, "s1")).await[0]["answered_at"].clone();

    assert_eq!(respuestas(&app, quien(OTRO, "s2")).await, Vec::<Value>::new());
    agente(
        &app,
        &format!("decisions/{id}/applied"),
        "tok",
        json!({ "who": quien(OTRO, "s2"), "result": "x", "answered_at": visto }),
    )
    .await
    .assert_status(404);
    assert!(Decision::find(id).await?.expect("la pregunta").applied_at.is_none());

    Ok(())
}

#[laravel::test]
async fn repetir_conserva_la_respuesta_y_cambiar_crea_otra(app: Application) -> laravel::Result<()> {
    preparar().await?;
    let id = preguntar(&app, json!({})).await?;
    responder(&app, id, "A").await?;
    let visto = respuestas(&app, quien(WHO, "s1")).await[0]["answered_at"].clone();
    assert_eq!(preguntar(&app, json!({ "urgent": true })).await?, id);
    assert_eq!(respuestas(&app, quien(WHO, "s1")).await.len(), 1);
    // Repetir la misma respuesta no le cambia la hora.
    responder(&app, id, "A").await?;
    assert_eq!(respuestas(&app, quien(WHO, "s1")).await[0]["answered_at"], visto);

    // Cada cambio se suma al anterior: basta con uno para que sea otra decisión.
    let mut ultima = id;
    let mut cambios = Map::new();
    let pasos = [
        json!({ "question": "¿Otra?" }),
        json!({ "context": "Hay tres" }),
        json!({ "example": null }),
        json!({ "options": [{ "label": "C" }] }),
    ];
    for paso in pasos {
        for (campo, valor) in paso.as_object().cloned().unwrap_or_default() {
            cambios.insert(campo, valor);
        }
        let nueva = preguntar(&app, Value::Object(cambios.clone())).await?;
        assert_ne!(ultima, nueva);
        ultima = nueva;
    }
    assert_eq!(Decision::query().count().await?, 1);
    assert!(respuestas(&app, quien(WHO, "s1")).await.is_empty());
    // La persona todavía veía la anterior.
    let cookie = sesion().await?;
    app.post(format!("/api/ui/decisions/{id}/answer"))
        .json(json!({ "answer": "A" }))
        .with_session(&cookie)
        .await
        .assert_status(409);
    assert!(Decision::find(ultima).await?.expect("la nueva").answer.is_none());

    Ok(())
}

#[laravel::test]
async fn una_respuesta_que_cambio_antes_de_aplicarse(app: Application) -> laravel::Result<()> {
    preparar().await?;
    app.freeze_second();
    let id = preguntar(&app, json!({})).await?;
    responder(&app, id, "A").await?;
    let viejo = respuestas(&app, quien(WHO, "s1")).await[0]["answered_at"].clone();
    app.travel(1000.microseconds()); // en el mismo segundo
    responder(&app, id, "B").await?;

    let aplicar = |visto: Value| json!({ "who": quien(WHO, "s1"), "result": "Queda así: B", "answered_at": visto });
    agente(&app, &format!("decisions/{id}/applied"), "tok", aplicar(viejo))
        .await
        .assert_status(409);
    agente(&app, &format!("decisions/{id}/applied"), "tok", aplicar(Value::Null))
        .await
        .assert_status(409);
    assert!(Decision::find(id).await?.expect("la pregunta").applied_at.is_none());

    let nueva = respuestas(&app, quien(WHO, "s1")).await;
    assert_eq!(nueva[0]["answer"], "B");
    agente(
        &app,
        &format!("decisions/{id}/applied"),
        "tok",
        aplicar(nueva[0]["answered_at"].clone()),
    )
    .await
    .assert_ok();

    Ok(())
}

#[laravel::test]
async fn dos_respuestas_seguidas_tienen_horas_distintas(app: Application) -> laravel::Result<()> {
    preparar().await?;
    app.freeze_second();
    let id = preguntar(&app, json!({})).await?;
    responder(&app, id, "A").await?;
    let primera = respuestas(&app, quien(WHO, "s1")).await[0]["answered_at"].clone();
    app.travel(1000.microseconds());
    responder(&app, id, "B").await?;
    let segunda = respuestas(&app, quien(WHO, "s1")).await[0]["answered_at"].clone();

    assert_ne!(primera, segunda);
    let subida = Decision::find(id)
        .await?
        .expect("la pregunta")
        .answered_at
        .expect("con hora");
    assert_eq!(fecha::json(subida), segunda.as_str().expect("texto"));

    Ok(())
}

#[laravel::test]
async fn cerrar_una_sin_responder(app: Application) -> laravel::Result<()> {
    preparar().await?;
    let id = preguntar(&app, json!({})).await?;
    agente(
        &app,
        &format!("decisions/{id}/applied"),
        "tok",
        json!({ "who": quien(WHO, "s1"), "result": "Ya no hace falta", "answered_at": null }),
    )
    .await
    .assert_ok();
    assert_eq!(
        Decision::find(id).await?.and_then(|d| d.result).as_deref(),
        Some("Ya no hace falta")
    );
    assert_eq!(preguntar(&app, json!({})).await?, id);

    Ok(())
}

#[laravel::test]
async fn leido_la_saca_del_tablero_y_no_renace(app: Application) -> laravel::Result<()> {
    preparar().await?;
    let cookie = sesion().await?;
    let id = preguntar(&app, json!({})).await?;
    app.delete(format!("/api/ui/decisions/{id}"))
        .with_session(&cookie)
        .await
        .assert_status(409);
    agente(
        &app,
        &format!("decisions/{id}/applied"),
        "tok",
        json!({ "who": quien(WHO, "s1"), "result": "x", "answered_at": null }),
    )
    .await
    .assert_ok();
    app.get("/api/ui/board")
        .with_session(&cookie)
        .await
        .assert_json_count_at("decisions", 1);

    app.delete(format!("/api/ui/decisions/{id}"))
        .with_session(&cookie)
        .await
        .assert_ok();
    assert_eq!(preguntar(&app, json!({})).await?, id);
    app.get("/api/ui/board")
        .with_session(&cookie)
        .await
        .assert_json_count_at("decisions", 0);

    Ok(())
}

#[laravel::test]
async fn aplicada_hace_24_horas_sale_del_tablero(app: Application) -> laravel::Result<()> {
    preparar().await?;
    let cookie = sesion().await?;
    let id = preguntar(&app, json!({})).await?;
    agente(
        &app,
        &format!("decisions/{id}/applied"),
        "tok",
        json!({ "who": quien(WHO, "s1"), "result": "x", "answered_at": null }),
    )
    .await
    .assert_ok();
    app.travel(23.hours());
    app.get("/api/ui/board")
        .with_session(&cookie)
        .await
        .assert_json_count_at("decisions", 1);
    app.travel(2.hours());
    app.get("/api/ui/board")
        .with_session(&cookie)
        .await
        .assert_json_count_at("decisions", 0);

    Ok(())
}

/// SecurityTest: el tope de la PC cuenta las preguntas visibles; repetir o cambiar una no cuenta.
#[laravel::test]
async fn tope_de_preguntas_por_pc_al_pedirlas_una_a_una(app: Application) -> laravel::Result<()> {
    preparar().await?;
    for i in 1..=100 {
        preguntar(&app, json!({ "key": format!("q{i}"), "question": format!("¿q{i}?") })).await?;
    }
    assert_eq!(Decision::query().count().await?, 100);

    // El tope es de la PC: el otro puesto tampoco puede sumar una nueva.
    let nueva = pregunta(json!({ "key": "nueva" }));
    agente(&app, "decisions", "tok", nueva.clone()).await.assert_status(422);
    let otra = json!({ "who": quien(OTRO, "s2"), "key": "nueva", "question": "¿nueva?", "options": [] });
    agente(&app, "decisions", "tok", otra).await.assert_status(422);
    assert_eq!(Decision::query().count().await?, 100);

    // Repetir o cambiar una que ya está no cuenta como nueva.
    preguntar(&app, json!({ "key": "q1" })).await?;
    preguntar(&app, json!({ "key": "q2", "question": "¿Otra?" })).await?;
    assert_eq!(Decision::query().count().await?, 100);

    Ok(())
}

/// Sin cabecera de agente, o con la credencial de otra PC, nadie llega a las preguntas.
#[laravel::test]
async fn las_preguntas_piden_credencial_de_agente(app: Application) -> laravel::Result<()> {
    preparar().await?;
    app.post("/api/v1/decisions")
        .json(pregunta(json!({})))
        .await
        .assert_status(401);
    agente(&app, "decisions", "otro", pregunta(json!({})))
        .await
        .assert_status(401);

    Ok(())
}

#[laravel::test]
async fn el_reporte_usa_las_mismas_reglas(app: Application) -> laravel::Result<()> {
    preparar().await?;
    let id = preguntar(&app, json!({})).await?;
    let mismo = {
        let mut q = pregunta(json!({}));
        q.as_object_mut().expect("objeto").remove("who");
        q
    };
    let reporte = |decisiones: Value| json!({ "who": quien(WHO, "s1"), "status": "working", "done": 0, "total": 0, "cards": [], "host": app::testing::muestra(), "decisions": decisiones });

    agente(&app, "report", "tok", reporte(json!([mismo.clone()])))
        .await
        .assert_ok();
    assert_eq!(Decision::query().filter(Decision::id.eq(id)).count().await?, 1);
    agente(&app, "report", "tok", reporte(json!([]))).await.assert_ok();
    assert_eq!(Decision::query().count().await?, 1);

    // Cambiar lo que la persona lee es otra decisión: la anterior sale.
    let mut otra = mismo;
    otra["question"] = json!("¿Otra?");
    agente(&app, "report", "tok", reporte(json!([otra]))).await.assert_ok();
    assert!(Decision::find(id).await?.is_none());

    Ok(())
}

/// La pregunta `id` como la ve la web.
async fn en_tablero(app: &Application, id: i64) -> laravel::Result<Value> {
    let tablero = app
        .get("/api/ui/board")
        .with_session(&sesion().await?)
        .await
        .assert_ok()
        .json();
    let preguntas = tablero["decisions"].as_array().cloned().unwrap_or_default();

    Ok(preguntas
        .into_iter()
        .find(|d| d["id"] == id)
        .expect("la pregunta en el tablero"))
}

/// El cuerpo de un reporte del puesto `api` con esas preguntas.
fn reporte_con(decisiones: Value) -> Value {
    json!({ "who": quien(WHO, "s1"), "status": "working", "done": 0, "total": 0, "cards": [],
        "host": app::testing::muestra(), "decisions": decisiones })
}

#[laravel::test]
async fn un_agente_anterior_pregunta_de_una_sola_opcion(app: Application) -> laravel::Result<()> {
    preparar().await?;
    let id = preguntar(&app, json!({})).await?;
    assert!(!Decision::find(id).await?.expect("la pregunta").multiple);
    assert_eq!(en_tablero(&app, id).await?["multiple"], false);
    // Un toque basta y queda respondida.
    responder(&app, id, "A").await?;
    let vista = en_tablero(&app, id).await?;
    assert_eq!(vista["answer"], "A");
    assert!(vista["answered_at"].is_string());

    Ok(())
}

#[laravel::test]
async fn varias_opciones_llegan_una_por_renglon_y_se_pueden_cambiar(app: Application) -> laravel::Result<()> {
    preparar().await?;
    let id = preguntar(&app, json!({ "multiple": true })).await?;
    assert_eq!(en_tablero(&app, id).await?["multiple"], true);

    responder(&app, id, "A\nB").await?;
    assert_eq!(respuestas(&app, quien(WHO, "s1")).await[0]["answer"], "A\nB");
    assert_eq!(en_tablero(&app, id).await?["answer"], "A\nB");

    responder(&app, id, "B\ny algo más").await?;
    assert_eq!(respuestas(&app, quien(WHO, "s1")).await[0]["answer"], "B\ny algo más");

    Ok(())
}

#[laravel::test]
async fn sin_elegir_ni_escribir_no_se_responde(app: Application) -> laravel::Result<()> {
    preparar().await?;
    let id = preguntar(&app, json!({ "multiple": true })).await?;
    for vacia in ["", " \n "] {
        app.post(format!("/api/ui/decisions/{id}/answer"))
            .json(json!({ "answer": vacia }))
            .with_session(&sesion().await?)
            .await
            .assert_status(422);
    }
    assert!(Decision::find(id).await?.expect("la pregunta").answered_at.is_none());

    Ok(())
}

#[laravel::test]
async fn una_multiple_ya_aplicada_no_se_cambia(app: Application) -> laravel::Result<()> {
    preparar().await?;
    let id = preguntar(&app, json!({ "multiple": true })).await?;
    responder(&app, id, "A\nB").await?;
    let visto = respuestas(&app, quien(WHO, "s1")).await[0]["answered_at"].clone();
    agente(
        &app,
        &format!("decisions/{id}/applied"),
        "tok",
        json!({ "who": quien(WHO, "s1"), "result": "Hechas las dos", "answered_at": visto }),
    )
    .await
    .assert_ok();

    app.post(format!("/api/ui/decisions/{id}/answer"))
        .json(json!({ "answer": "A" }))
        .with_session(&sesion().await?)
        .await
        .assert_status(409)
        .assert_exact_json(json!({ "message": "El agente ya aplicó esta respuesta y no se puede cambiar." }));
    assert_eq!(
        Decision::find(id).await?.and_then(|d| d.answer).as_deref(),
        Some("A\nB")
    );

    Ok(())
}

#[laravel::test]
async fn cambiar_la_marca_es_otra_pregunta(app: Application) -> laravel::Result<()> {
    preparar().await?;
    let una = preguntar(&app, json!({})).await?;
    responder(&app, una, "A").await?;
    // Decir `false` es lo mismo que no decir nada.
    assert_eq!(preguntar(&app, json!({ "multiple": false })).await?, una);

    let varias = preguntar(&app, json!({ "multiple": true })).await?;
    assert_ne!(varias, una);
    assert!(respuestas(&app, quien(WHO, "s1")).await.is_empty());
    assert_eq!(preguntar(&app, json!({ "multiple": true })).await?, varias);
    assert_ne!(preguntar(&app, json!({})).await?, varias);
    assert_eq!(Decision::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn varias_respuestas_sin_opciones_se_rechaza(app: Application) -> laravel::Result<()> {
    preparar().await?;
    let mensaje =
        json!({ "message": "Una pregunta de varias respuestas necesita opciones. Agréguelas o quite «multiple»." });
    let mala = pregunta(json!({ "multiple": true, "options": [] }));

    agente(&app, "decisions", "tok", mala.clone())
        .await
        .assert_status(422)
        .assert_exact_json(mensaje.clone());
    let mut suelta = mala;
    suelta.as_object_mut().expect("objeto").remove("who");
    agente(&app, "report", "tok", reporte_con(json!([suelta])))
        .await
        .assert_status(422)
        .assert_exact_json(mensaje);
    assert_eq!(Decision::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn el_reporte_tambien_acepta_la_marca(app: Application) -> laravel::Result<()> {
    preparar().await?;
    let pregunta = json!({ "key": "k", "question": "¿Cuáles?", "options": [{ "label": "A" }], "multiple": true });
    agente(&app, "report", "tok", reporte_con(json!([pregunta])))
        .await
        .assert_ok();
    let guardada = Decision::query().first().await?.expect("la pregunta");
    assert!(guardada.multiple);

    Ok(())
}

#[laravel::test]
async fn una_opcion_queda_en_un_solo_renglon(app: Application) -> laravel::Result<()> {
    preparar().await?;
    let opciones = json!([{ "label": "uno\r\ndos" }, { "label": "tres\u{2028}cuatro" }]);
    let etiquetas = |d: &Decision| d.options.0.iter().map(|o| o.label.clone()).collect::<Vec<_>>();

    let id = preguntar(&app, json!({ "options": opciones.clone() })).await?;
    let guardada = Decision::find(id).await?.expect("la pregunta");
    assert_eq!(etiquetas(&guardada), ["uno dos", "tres cuatro"]);

    let pregunta = json!({ "key": "k", "question": "¿Cuáles?", "options": opciones, "multiple": true });
    agente(&app, "report", "tok", reporte_con(json!([pregunta])))
        .await
        .assert_ok();
    let guardada = Decision::query()
        .filter(Decision::key.eq("k"))
        .first()
        .await?
        .expect("la pregunta");
    assert_eq!(etiquetas(&guardada), ["uno dos", "tres cuatro"]);

    Ok(())
}

async fn escuchar(app: &Application, who: Value, listening: Value) -> laravel::testing::TestResponse {
    agente(app, "answers", "tok", json!({ "who": who, "listening": listening })).await
}

#[laravel::test]
async fn cuantas_siguen_sin_aplicar(app: Application) -> laravel::Result<()> {
    preparar().await?;
    agente(&app, "answers", "tok", json!({ "who": quien(WHO, "s1") }))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "answers": [], "pending": 0, "inbox": [] }));

    let mut ids = Vec::new();
    for key in ["sin-responder", "respondida", "aplicada", "cerrada"] {
        ids.push(preguntar(&app, json!({ "key": key, "question": key })).await?);
    }
    responder(&app, ids[1], "A").await?;
    responder(&app, ids[2], "A").await?;
    let contestadas = respuestas(&app, quien(WHO, "s1")).await;
    for (id, visto) in [(ids[2], contestadas[1]["answered_at"].clone()), (ids[3], Value::Null)] {
        agente(
            &app,
            &format!("decisions/{id}/applied"),
            "tok",
            json!({ "who": quien(WHO, "s1"), "result": "x", "answered_at": visto }),
        )
        .await
        .assert_ok();
    }

    // Escuchar no cambia lo que se recibe.
    let callado = agente(&app, "answers", "tok", json!({ "who": quien(WHO, "s1") }))
        .await
        .assert_ok()
        .json();
    let escucha = escuchar(&app, quien(WHO, "s1"), json!(true)).await.assert_ok().json();
    assert_eq!(callado, escucha);
    assert_eq!(callado["pending"], 2);
    assert_eq!(callado["answers"].as_array().map(Vec::len), Some(1));
    assert_eq!(callado["answers"][0]["id"], ids[1]);

    // Otro puesto no recibe nada, y con la sesión de otro no se escucha.
    escuchar(&app, quien(OTRO, "s2"), json!(true))
        .await
        .assert_exact_json(json!({ "answers": [], "pending": 0, "inbox": [] }));
    escuchar(&app, quien(WHO, "s2"), json!(true)).await.assert_status(409);
    escuchar(&app, quien("no-hay", "s1"), json!(true))
        .await
        .assert_status(404);
    escuchar(&app, quien(WHO, "s1"), json!("quizás"))
        .await
        .assert_status(422);

    Ok(())
}

#[laravel::test]
async fn escuchar_no_toca_seen_at(app: Application) -> laravel::Result<()> {
    preparar().await?;
    app.freeze_second();
    let visto = async || -> laravel::Result<_> {
        let station = Station::query().filter(Station::section.eq(WHO)).first().await?;
        Ok(station.expect("el puesto").seen_at)
    };
    respuestas(&app, quien(WHO, "s1")).await;
    let antes = visto().await?;
    assert_eq!(antes, Some(fecha::ahora()));

    app.travel(10.minutes());
    escuchar(&app, quien(WHO, "s1"), json!(true)).await.assert_ok();
    assert_eq!(visto().await?, antes);
    respuestas(&app, quien(WHO, "s1")).await;
    assert_eq!(visto().await?, Some(fecha::ahora()));

    Ok(())
}
