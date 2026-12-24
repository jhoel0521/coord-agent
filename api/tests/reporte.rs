//! El reporte de un puesto y la lectura de tarjetas: ReportTest.php y lo de reporte de las demás pruebas.
use std::sync::{Arc, Mutex};

use app::coord::notifier::PushGateway;
use app::models::{Card, Decision, Host, PushSubscription, Station};
use app::testing::{agente, configure, muestra, pc, puesto, sesion, who};
use laravel::db::{self, col};
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};

fn create() -> Application {
    configure().with_env("COORD_TZ", "America/Lima").create()
}

/// Las 10:05 en Lima, con una PC (`tok`) y el puesto `api`.
async fn preparar(app: &Application) -> laravel::Result<Station> {
    a_las(app, "10:05");
    let host = pc("tok").await?;

    puesto(host.id, "api").await
}

fn lima(dia: &str, hora: &str) -> Timestamp {
    format!("{dia}T{hora}:00-05:00").parse().expect("hora válida")
}

fn a_las(app: &Application, hora: &str) {
    app.travel_to(lima("2026-12-23", hora));
}

fn tarjeta(key: &str, mas: Value) -> Value {
    mezclar(
        json!({ "key": key, "col": "doing", "important": false, "title": format!("Tarea {key}") }),
        mas,
    )
}

fn mezclar(mut base: Value, mas: Value) -> Value {
    for (campo, valor) in mas.as_object().expect("un objeto") {
        base[campo] = valor.clone();
    }

    base
}

fn cuerpo(cards: Value, mas: Value) -> Value {
    mezclar(
        json!({ "who": who("api"), "status": "working", "done": 12, "total": 30, "cards": cards, "host": muestra() }),
        mas,
    )
}

async fn reportar(app: &Application, cards: Value, mas: Value) -> TestResponse {
    agente(app, "report", "tok", cuerpo(cards, mas)).await
}

async fn tarjetas() -> laravel::Result<Vec<Card>> {
    Card::query().order_by(Card::key).get().await
}

async fn claves() -> laravel::Result<Vec<String>> {
    Ok(tarjetas().await?.into_iter().map(|card| card.key).collect())
}

async fn una(key: &str) -> laravel::Result<Card> {
    Card::query().filter(Card::key.eq(key)).first_or_fail().await
}

async fn leer(key: &str) -> laravel::Result<()> {
    db::table("cards")
        .filter(col("key").eq(key))
        .update(db::values! { read_at: "2026-12-23 15:00:00" })
        .await?;

    Ok(())
}

async fn estacion() -> laravel::Result<Station> {
    Station::query()
        .filter(Station::section.eq("api"))
        .first_or_fail()
        .await
}

fn foto<T: serde::Serialize>(filas: &[T]) -> Value {
    serde_json::to_value(filas).expect("se puede serializar")
}

/// Un dispositivo suscrito y los avisos que le llegan.
async fn avisos(app: &Application) -> laravel::Result<Arc<Mutex<Vec<Value>>>> {
    // Lo que avisó un reporte anterior termina de salir antes de empezar a escuchar.
    app::testing::esperar_avisos(app).await;
    create!(PushSubscription {
        endpoint: "https://fcm.googleapis.com/x",
        p256dh: "p",
        auth: "a"
    })
    .await?;
    let llegados = Arc::new(Mutex::new(Vec::new()));
    let copia = llegados.clone();
    app.swap(PushGateway::fake(move |_, json, _| {
        copia.lock().unwrap().push(serde_json::from_str(json)?);
        Ok(201)
    }));

    Ok(llegados)
}

#[laravel::test(app = create)]
async fn el_reporte_reemplaza_las_tarjetas(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    reportar(
        &app,
        json!([tarjeta("a", json!({})), tarjeta("b", json!({}))]),
        json!({}),
    )
    .await
    .assert_ok()
    .assert_json(json!({ "unread_important": 0, "answers": [] }));
    reportar(
        &app,
        json!([tarjeta("b", json!({})), tarjeta("c", json!({}))]),
        json!({}),
    )
    .await
    .assert_ok();

    async {
        assert_eq!(claves().await?, ["b", "c"]);
        let station = estacion().await?;
        assert_eq!(
            (station.done, station.total, station.status.as_str()),
            (12, 30, "working")
        );
        assert_eq!(Host::query().first_or_fail().await?.ram_free_mb, Some(60000));
        Ok(())
    }
    .await
}

#[laravel::test(app = create)]
async fn repetir_un_reporte_no_cambia_nada(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    let cards = json!([
        tarjeta("a", json!({ "important": true, "summary": "algo" })),
        tarjeta("b", json!({}))
    ]);
    let decisions = json!({ "decisions": [{ "key": "d", "question": "¿Cuál?", "options": [{ "label": "A" }] }] });
    reportar(&app, cards.clone(), decisions.clone()).await.assert_ok();
    let antes = async {
        leer("b").await?;
        Ok::<_, laravel::Error>((foto(&tarjetas().await?), foto(&Decision::query().get().await?)))
    }
    .await?;

    a_las(&app, "10:30");
    reportar(&app, cards, decisions).await.assert_ok();
    let despues =
        async { Ok::<_, laravel::Error>((foto(&tarjetas().await?), foto(&Decision::query().get().await?))) }.await?;
    assert_eq!(antes, despues);

    Ok(())
}

#[laravel::test(app = create)]
async fn el_objetivo_es_opcional_y_la_nota_no(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    reportar(&app, json!([]), json!({ "note": "algo" })).await.assert_ok();
    let station = estacion().await?;
    assert_eq!((station.goal.as_str(), station.note.as_deref()), ("MVP", Some("algo")));

    reportar(&app, json!([]), json!({ "goal": "Resolver todas las issues" }))
        .await
        .assert_ok();
    let station = estacion().await?;
    assert_eq!(
        (station.goal.as_str(), station.note),
        ("Resolver todas las issues", None)
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn una_importante_sin_leer_se_queda_aunque_ya_no_venga(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    reportar(
        &app,
        json!([
            tarjeta("a", json!({ "important": true })),
            tarjeta("kill-7", json!({ "col": "done" }))
        ]),
        json!({}),
    )
    .await
    .assert_json(json!({ "unread_important": 1 }));
    let antes = una("a").await?.updated_at;

    a_las(&app, "10:30");
    reportar(&app, json!([]), json!({}))
        .await
        .assert_json(json!({ "unread_important": 1 }));
    reportar(&app, json!([]), json!({})).await.assert_ok();
    async {
        assert_eq!(claves().await?, ["a", "kill-7"]);
        let card = una("a").await?;
        assert!(card.dropped);
        assert_eq!(card.updated_at, antes);
        leer("a").await?;
        leer("kill-7").await
    }
    .await?;

    reportar(&app, json!([]), json!({}))
        .await
        .assert_json(json!({ "unread_important": 0 }));
    assert!(claves().await?.is_empty());

    Ok(())
}

#[laravel::test(app = create)]
async fn una_retirada_que_vuelve_no_es_una_novedad(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    let cards = json!([tarjeta("a", json!({ "important": true }))]);
    reportar(&app, cards.clone(), json!({})).await.assert_ok();
    let antes = una("a").await?.updated_at;
    reportar(&app, json!([]), json!({})).await.assert_ok();

    a_las(&app, "10:30");
    let llegados = avisos(&app).await?;
    reportar(&app, cards, json!({})).await.assert_ok();
    let card = una("a").await?;
    assert!(!card.dropped);
    assert_eq!(card.updated_at, antes);
    app::testing::esperar_avisos(&app).await;
    assert!(llegados.lock().unwrap().is_empty());

    Ok(())
}

#[laravel::test(app = create)]
async fn una_leida_vuelve_a_no_leida_si_cambia_titulo_columna_o_pasa_a_importante(
    app: Application,
) -> laravel::Result<()> {
    preparar(&app).await?;
    let primeras = ["a", "b", "c"].map(|key| tarjeta(key, json!({})));
    let d = tarjeta("d", json!({ "important": true }));
    reportar(&app, json!([primeras[0], primeras[1], primeras[2], d]), json!({}))
        .await
        .assert_ok();
    async {
        for key in ["a", "b", "c", "d"] {
            leer(key).await?;
        }
        Ok::<_, laravel::Error>(())
    }
    .await?;

    reportar(
        &app,
        json!([
            tarjeta("a", json!({ "title": "Otro" })),
            tarjeta("b", json!({ "col": "done" })),
            tarjeta("c", json!({ "important": true })),
            tarjeta("d", json!({ "summary": "más", "important": false })),
        ]),
        json!({}),
    )
    .await
    .assert_ok();

    let sin_leer: Vec<String> = tarjetas()
        .await?
        .into_iter()
        .filter(|c| c.read_at.is_none())
        .map(|c| c.key)
        .collect();
    assert_eq!(sin_leer, ["a", "b", "c"]);

    Ok(())
}

#[laravel::test(app = create)]
async fn updated_at_cambia_con_el_contenido_y_no_con_el_lugar(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    let [a, b] = ["a", "b"].map(|key| tarjeta(key, json!({})));
    reportar(&app, json!([a, b]), json!({})).await.assert_ok();
    leer("a").await?;
    let antes = una("a").await?;

    a_las(&app, "10:30");
    reportar(&app, json!([b, a]), json!({})).await.assert_ok();
    let movida = una("a").await?;
    assert_eq!((movida.position, movida.updated_at), (1, antes.updated_at));

    reportar(&app, json!([b, tarjeta("a", json!({ "summary": "otro" }))]), json!({}))
        .await
        .assert_ok();
    let cambiada = una("a").await?;
    assert!(cambiada.updated_at > antes.updated_at);
    assert_eq!(cambiada.read_at, antes.read_at);

    Ok(())
}

#[laravel::test(app = create)]
async fn todo_o_nada(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    reportar(&app, json!([tarjeta("a", json!({}))]), json!({}))
        .await
        .assert_ok();
    let llegados = async {
        db::query!(
            "CREATE TRIGGER falla BEFORE INSERT ON cards WHEN NEW.key = 'falla' BEGIN SELECT RAISE(ABORT, 'no'); END"
        )
        .statement()
        .await?;
        avisos(&app).await
    }
    .await?;

    let cards = json!([tarjeta("b", json!({ "important": true })), tarjeta("falla", json!({}))]);
    reportar(&app, cards, json!({ "status": "done" }))
        .await
        .assert_status(500);

    async {
        assert_eq!(claves().await?, ["a"]);
        assert_eq!(estacion().await?.status, "working");
        Ok::<_, laravel::Error>(())
    }
    .await?;
    app::testing::esperar_avisos(&app).await;
    assert!(llegados.lock().unwrap().is_empty());

    Ok(())
}

#[laravel::test(app = create)]
async fn avisa_solo_de_las_importantes_nuevas(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    reportar(&app, json!([tarjeta("vieja", json!({}))]), json!({}))
        .await
        .assert_ok();
    let llegados = avisos(&app).await?;
    let cards = json!([
        tarjeta("vieja", json!({ "important": true })),
        tarjeta("nueva", json!({ "important": true })),
        tarjeta("comun", json!({})),
    ]);
    reportar(&app, cards.clone(), json!({})).await.assert_ok();
    reportar(&app, cards, json!({})).await.assert_ok();

    app::testing::esperar_avisos(&app).await;
    let llegados = llegados.lock().unwrap();
    assert_eq!(llegados.len(), 1);
    assert_eq!(
        (&llegados[0]["title"], &llegados[0]["body"]),
        (&json!("Aviso importante · demo-app"), &json!("Tarea nueva"))
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn datos_que_no_se_admiten(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    let trece: Vec<Value> = (1..=13).map(|i| tarjeta(&format!("k{i}"), json!({}))).collect();
    reportar(&app, json!(trece), json!({})).await.assert_status(422);
    reportar(
        &app,
        json!([tarjeta("a", json!({})), tarjeta("a", json!({}))]),
        json!({}),
    )
    .await
    .assert_status(422);
    reportar(
        &app,
        json!([tarjeta("a", json!({ "title": "x".repeat(121) }))]),
        json!({}),
    )
    .await
    .assert_status(422);
    reportar(&app, json!([]), json!({ "status": "otro" }))
        .await
        .assert_status(422);
    let largo = "a".repeat(121);
    for (campo, valor) in [("section", largo.clone()), ("eta", largo), ("ref", "a".repeat(501))] {
        reportar(&app, json!([tarjeta("a", json!({ campo: valor }))]), json!({}))
            .await
            .assert_status(422);
    }
    // `null` no es lo mismo que no mandar el campo.
    reportar(&app, json!([tarjeta("a", json!({ "important": null }))]), json!({}))
        .await
        .assert_status(422);
    reportar(&app, json!([]), json!({ "decisions": null }))
        .await
        .assert_status(422);
    reportar(&app, Value::Null, json!({})).await.assert_status(422);
    assert!(claves().await?.is_empty());

    reportar(
        &app,
        json!([tarjeta("a", json!({ "ref": "a".repeat(500) }))]),
        json!({}),
    )
    .await
    .assert_ok();
    reportar(
        &app,
        json!([tarjeta("a", json!({ "important": "1" }))]),
        json!({ "done": "3" }),
    )
    .await
    .assert_ok();

    Ok(())
}

#[laravel::test(app = create)]
async fn los_campos_malos_salen_en_el_orden_de_php(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    let revise = |campos: &str| json!({ "message": format!("Revise estos datos y vuelva a intentar: {campos}.") });
    let casos = [
        (json!({}), "host, status, done, total, cards"),
        (
            cuerpo(json!([{}, {}]), json!({})),
            "cards.0.key, cards.1.key, cards.0.col, cards.1.col, cards.0.title, cards.1.title",
        ),
        (
            cuerpo(json!(["x"]), json!({})),
            "cards.0.key, cards.0.col, cards.0.title",
        ),
        (
            cuerpo(json!([]), json!({ "who": null })),
            "who.root, who.section, who.session",
        ),
        (cuerpo(json!([]), json!({ "host": {} })), "host"),
        (cuerpo(json!([]), json!({ "host": "x" })), "host"),
        (
            cuerpo(json!([tarjeta("a", json!({})), tarjeta("a", json!({}))]), json!({})),
            "cards.0.key, cards.1.key",
        ),
    ];
    for (mandado, campos) in casos {
        agente(&app, "report", "tok", mandado)
            .await
            .assert_status(422)
            .assert_exact_json(revise(campos));
    }

    Ok(())
}

#[laravel::test(app = create)]
async fn datos_imposibles_de_la_pc(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    for mal in [
        json!({ "temp_c": "1e999" }),
        json!({ "temp_c": -51 }),
        json!({ "cpu_pct": 101 }),
        json!({ "ram_free_mb": "1e999" }),
    ] {
        reportar(&app, json!([]), json!({ "host": mezclar(muestra(), mal) }))
            .await
            .assert_status(422);
    }

    Ok(())
}

#[laravel::test(app = create)]
async fn otra_sesion_o_un_puesto_que_no_existe(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    let otra = json!({ "who": mezclar(who("api"), json!({ "session": "s9" })), "status": "done" });
    reportar(&app, json!([tarjeta("a", json!({}))]), otra)
        .await
        .assert_status(409);
    reportar(&app, json!([]), json!({ "who": who("nada") }))
        .await
        .assert_not_found();

    async {
        assert_eq!(
            (estacion().await?.status.as_str(), claves().await?.len()),
            ("working", 0)
        );
        Ok(())
    }
    .await
}

#[laravel::test(app = create)]
async fn el_reporte_de_las_14_29_cuenta_como_el_de_las_14_30(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    a_las(&app, "14:29");
    let proximo = |respuesta: &TestResponse| {
        respuesta.json()["next_report_at"]
            .as_str()
            .and_then(|t| t.parse::<Timestamp>().ok())
    };
    let respuesta = reportar(&app, json!([]), json!({})).await;
    assert_eq!(proximo(respuesta.assert_ok()), Some(lima("2026-12-23", "15:00")));
    // start y status usan la hora actual.
    let estado = app.get("/api/v1/status").token("tok").await;
    assert_eq!(proximo(estado.assert_ok()), Some(lima("2026-12-23", "14:30")));

    Ok(())
}

#[laravel::test(app = create)]
async fn de_noche_dice_que_la_persona_no_esta(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    a_las(&app, "23:00");
    let respuesta = reportar(&app, json!([]), json!({})).await;
    respuesta
        .assert_ok()
        .assert_json(json!({ "human": { "available": false } }));
    let proximo: Timestamp = respuesta.json()["next_report_at"].as_str().expect("fecha").parse()?;
    assert_eq!(proximo, lima("2026-12-24", "00:00"));

    a_las(&app, "07:59");
    reportar(&app, json!([]), json!({}))
        .await
        .assert_json(json!({ "human": { "available": true } }));

    Ok(())
}

#[laravel::test(app = create)]
async fn el_texto_del_agente_entra_limpio(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    let familia = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let sucio = "uno\r\n\tdos\u{0000}\u{0085}\u{2029}\u{2066}tres";
    let limpio = "uno\n\tdostres";
    reportar(
        &app,
        json!([{ "key": "a\nb", "col": "doing", "title": sucio, "summary": sucio }]),
        json!({
            "note": sucio, "goal": format!("Meta\nfinal {familia}"),
            "decisions": [{ "key": "d", "question": sucio, "context": sucio, "example": sucio, "options": [{ "label": sucio, "detail": sucio }] }],
        }),
    )
    .await
    .assert_ok();

    async {
        let station = estacion().await?;
        let card = una("a b").await?;
        assert_eq!(
            (station.note.as_deref(), station.goal),
            (Some(limpio), format!("Meta final {familia}"))
        );
        assert_eq!(
            (card.title.as_str(), card.summary.as_deref()),
            ("uno dos tres", Some(limpio))
        );
        let decision = foto(&Decision::query().get().await?);
        for campo in ["question", "context", "example"] {
            assert_eq!(decision[0][campo], limpio);
        }
        Ok::<_, laravel::Error>(())
    }
    .await?;

    // Lo que queda vacío al limpiar es como si no viniera.
    reportar(&app, json!([]), json!({ "goal": "\u{1}\u{202E}" }))
        .await
        .assert_ok();
    assert_eq!(estacion().await?.goal, format!("Meta final {familia}"));

    Ok(())
}

#[laravel::test(app = create)]
async fn tope_de_preguntas_por_reporte_y_por_pc(app: Application) -> laravel::Result<()> {
    let station = preparar(&app).await?;
    async {
        puesto(station.host_id, "web").await?;
        let otra = pc("otra").await?;
        puesto(otra.id, "api").await
    }
    .await?;
    let pregunta = |key: &str, texto: &str| json!({ "key": key, "question": texto, "options": [] });
    let tanda = |desde: u32, cuantas: u32| json!({ "decisions": (desde..desde + cuantas).map(|i| pregunta(&format!("q{i}"), &format!("¿q{i}?"))).collect::<Vec<_>>() });
    let total = async || Decision::query().count().await;

    reportar(&app, json!([]), tanda(1, 13)).await.assert_status(422);
    for i in 0..8 {
        reportar(&app, json!([]), tanda(1 + i * 12, 12)).await.assert_ok();
    }
    reportar(&app, json!([]), tanda(97, 4)).await.assert_ok();
    assert_eq!(total().await?, 100);

    // El tope es de la PC, no del puesto, y un reporte rechazado no cambia nada.
    let mas = json!({ "who": who("web"), "status": "done", "decisions": [pregunta("nueva", "¿nueva?")] });
    let rechazado = reportar(&app, json!([]), mas).await;
    assert!(
        rechazado.assert_status(422).json()["message"]
            .as_str()
            .is_some_and(|m| m.contains("100 preguntas"))
    );
    let web = Station::query()
        .filter(Station::section.eq("web"))
        .first_or_fail()
        .await?;
    assert_eq!(web.status, "working");

    // Repetir o cambiar una que ya está no cuenta como nueva.
    let repetidas = json!({ "decisions": [pregunta("q1", "¿q1?"), pregunta("q2", "¿Otra?")] });
    reportar(&app, json!([]), repetidas).await.assert_ok();
    agente(
        &app,
        "report",
        "otra",
        cuerpo(json!([]), json!({ "decisions": [pregunta("q1", "¿q1?")] })),
    )
    .await
    .assert_ok();
    assert_eq!(total().await?, 101);

    Ok(())
}

#[laravel::test(app = create)]
async fn las_importantes_que_ya_no_se_reportan_no_se_acumulan(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    async {
        let otra = pc("otra").await?;
        puesto(otra.id, "api").await
    }
    .await?;
    let ronda = |ronda: u32| {
        json!(
            (1..=12)
                .map(|i| {
                    let key = format!("r{ronda}-{i}");
                    json!({ "key": key, "col": "doing", "title": key, "important": true })
                })
                .collect::<Vec<_>>()
        )
    };

    agente(&app, "report", "otra", cuerpo(ronda(0), json!({})))
        .await
        .assert_ok();
    agente(&app, "report", "otra", cuerpo(json!([]), json!({})))
        .await
        .assert_ok();
    for i in 1..=11 {
        reportar(&app, ronda(i), json!({})).await.assert_ok();
    }
    reportar(&app, json!([]), json!({}))
        .await
        .assert_json(json!({ "unread_important": 100 }));

    let claves = claves().await?;
    assert_eq!(claves.len(), 112); // 100 de esta PC y las 12 de la otra
    let esta = |key: &str| claves.iter().any(|c| c == key);
    assert!(!esta("r1-12"));
    assert!(esta("r11-12") && esta("r3-9") && esta("r0-1"));

    Ok(())
}

#[laravel::test(app = create)]
async fn marcar_como_leidas_solo_las_pedidas_y_deshacer(app: Application) -> laravel::Result<()> {
    let mine = preparar(&app).await?;
    let ids = async {
        let other = puesto(mine.host_id, "web").await?;
        let mut ids = Vec::new();
        for (station_id, key, col, dropped) in [
            (mine.id, "hecha", "done", false),
            (mine.id, "marcha", "doing", false),
            (mine.id, "ida", "todo", true),
            (other.id, "ajena", "done", false),
        ] {
            ids.push(
                create!(Card {
                    station_id,
                    key,
                    col,
                    title: key,
                    important: true,
                    dropped
                })
                .await?
                .id,
            );
        }
        ids.pop();
        Ok::<_, laravel::Error>(ids)
    }
    .await?;
    let sesion = sesion().await?;
    let marcar = async |read: bool| {
        app.post("/api/ui/cards/read")
            .with_session(&sesion)
            .json(json!({ "ids": ids, "read": read }))
            .await
            .assert_ok();
    };
    let titulos = async || {
        let tablero = app.get("/api/ui/board").with_session(&sesion).await;
        let mut titulos: Vec<String> = tablero.assert_ok().json()["cards"]
            .as_array()
            .expect("tarjetas")
            .iter()
            .map(|card| card["title"].as_str().expect("título").to_owned())
            .collect();
        titulos.sort();
        titulos
    };
    let antes = una("marcha").await?.updated_at;

    app.travel(5.minutes());
    marcar(true).await;
    async {
        let marcha = una("marcha").await?;
        assert_eq!(marcha.updated_at, antes);
        assert!(una("ajena").await?.read_at.is_none());
        // Con espacio y sin zona, como lo guarda PHP.
        let id = marcha.id;
        let guardado: Option<String> = db::query!("SELECT read_at FROM cards WHERE id = {id}").scalar().await?;
        assert_eq!(guardado.as_deref(), Some("2026-12-23 15:10:00"));
        Ok::<_, laravel::Error>(())
    }
    .await?;
    assert_eq!(titulos().await, ["ajena", "marcha"]);

    marcar(false).await;
    assert_eq!(titulos().await, ["ajena", "hecha", "ida", "marcha"]);

    Ok(())
}

#[laravel::test(app = create)]
async fn leer_pide_ids_y_read(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    let sesion = sesion().await?;
    for mal in [
        json!({}),
        json!({ "ids": null, "read": true }),
        json!({ "ids": ["x"], "read": true }),
        json!({ "ids": [] }),
    ] {
        app.post("/api/ui/cards/read")
            .with_session(&sesion)
            .json(mal)
            .await
            .assert_status(422);
    }
    app.post("/api/ui/cards/read")
        .with_session(&sesion)
        .json(json!({ "ids": [], "read": "1" }))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test(app = create)]
async fn los_tipos_que_admite_php(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    for si in [json!(true), json!(1), json!("1"), json!(false), json!(0), json!("0")] {
        reportar(&app, json!([tarjeta("a", json!({ "important": si }))]), json!({}))
            .await
            .assert_ok();
    }
    let sesion = sesion().await?;
    for no in [json!("true"), json!("on"), json!("yes"), json!(2)] {
        reportar(&app, json!([tarjeta("a", json!({ "important": no }))]), json!({}))
            .await
            .assert_status(422);
        app.post("/api/ui/cards/read")
            .with_session(&sesion)
            .json(json!({ "ids": [], "read": no }))
            .await
            .assert_status(422);
    }
    for mal in [
        json!({ "ids": "x", "read": true }),
        json!({ "ids": [1.5], "read": true }),
        json!({ "ids": [], "read": "x" }),
    ] {
        app.post("/api/ui/cards/read")
            .with_session(&sesion)
            .json(mal)
            .await
            .assert_status(422);
    }
    let id = una("a").await?.id.to_string();
    app.post("/api/ui/cards/read")
        .with_session(&sesion)
        .json(json!({ "ids": [id], "read": "1" }))
        .await
        .assert_ok();
    assert!(una("a").await?.read_at.is_some());

    reportar(&app, json!([]), json!({ "done": true, "total": true }))
        .await
        .assert_ok();
    let station = estacion().await?;
    assert_eq!((station.done, station.total), (1, 1));
    let host = mezclar(muestra(), json!({ "cpu_pct": "12.5", "temp_c": "40" }));
    reportar(&app, json!([]), json!({ "done": 0, "total": "0", "host": host }))
        .await
        .assert_ok();
    reportar(
        &app,
        json!([]),
        json!({ "host": mezclar(muestra(), json!({ "cpu_pct": "1e999" })) }),
    )
    .await
    .assert_status(422);

    // Los largos se cuentan en letras, no en bytes.
    let n = |veces: usize| "ñ".repeat(veces);
    let larga = json!({ "key": n(2000), "col": "doing", "title": n(120), "summary": n(2000), "section": n(120), "eta": n(120), "ref": n(500) });
    reportar(&app, json!([larga]), json!({ "goal": n(120), "note": n(2000) }))
        .await
        .assert_ok();

    // Vacíos como ausentes.
    let vacia = tarjeta("v", json!({ "summary": "", "section": "", "eta": "", "ref": "" }));
    reportar(&app, json!([vacia]), json!({ "note": "", "goal": "  " }))
        .await
        .assert_ok();
    let (station, card) = (estacion().await?, una("v").await?);
    assert_eq!((station.goal, station.note), (n(120), None));
    assert_eq!(
        (card.summary, card.section, card.eta, card.referencia),
        (None, None, None, None)
    );

    Ok(())
}

#[laravel::test(app = create)]
async fn un_numero_infinito_no_entra(app: Application) -> laravel::Result<()> {
    preparar(&app).await?;
    let crudo = r#"{"who":{"root":"/demo-app","section":"api","session":"s1"},"status":"working","done":0,"total":0,"cards":[],"host":{"temp_c":1e999}}"#;
    app.post("/api/v1/report")
        .token("tok")
        .header("content-type", "application/json")
        .body(crudo)
        .await
        .assert_status(422);

    Ok(())
}
