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
