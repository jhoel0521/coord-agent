//! El núcleo: errores, sesión, límites, fechas y la forma de los modelos.
use app::coord::stations::{DecisionInput, Who};
use app::coord::{fecha, solo};
use app::models::{Credential, Decision, Host, Opcion, PersonSession};
use app::testing::{CLAVE, USUARIO, agente, pc, puesto, sesion};
use laravel::db;
use laravel::model::create;
use laravel::prelude::Request;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

const NO_HAY: &str = "No se encontró lo que pidió. Actualice e intente de nuevo.";
const SIN_JSON: &str = "Envíe el pedido como JSON en UTF-8.";

#[laravel::test]
async fn los_errores_salen_en_espanol_tambien_sin_accept(app: Application) -> laravel::Result<()> {
    pc("tok").await?;

    app.get("/api/v1/nada")
        .await
        .assert_not_found()
        .assert_exact_json(json!({ "message": NO_HAY }));
    app.get("/api/ui/nada")
        .await
        .assert_not_found()
        .assert_exact_json(json!({ "message": NO_HAY }));
    app.delete("/api/v1/status")
        .await
        .assert_status(405)
        .assert_exact_json(json!({ "message": "Esta dirección no admite ese tipo de pedido." }));
    app.get("/api/ui/board")
        .await
        .assert_status(401)
        .assert_exact_json(json!({ "message": "Inicie sesión para continuar." }));
    app.get("/api/ui/board")
        .token("tok")
        .await
        .assert_status(403)
        .assert_exact_json(json!({ "message": "Solo la persona puede hacer esto." }));
    app.get("/api/v1/status")
        .token("otro")
        .await
        .assert_status(401)
        .assert_exact_json(json!({
            "message": "La credencial no sirve o fue revocada. Vuelva a conectar esta PC con «coord login»."
        }));
    // Con su credencial pasa: lo que conteste el manejador es de sus propias pruebas.
    assert_ne!(app.get("/api/v1/status").token("tok").await.status().as_u16(), 401);
    agente(&app, "leases/x/beat", "tok", json!({})).await.assert_not_found();

    // La credencial anota su último uso.
    assert!(
        Credential::query()
            .first()
            .await?
            .and_then(|c| c.last_used_at)
            .is_some()
    );

    Ok(())
}

#[laravel::test]
async fn sin_csrf_es_419(app: Application) {
    app.post("/api/ui/logout")
        .header("sec-fetch-site", "cross-site")
        .await
        .assert_status(419)
        .assert_exact_json(json!({ "message": "La página caducó. Recárguela e intente de nuevo." }));
    assert_ne!(app.post("/api/ui/logout").await.status().as_u16(), 419);
    app.get("/api/ui/session")
        .await
        .assert_cookie_present("XSRF-TOKEN")
        .assert_cookie_present("coord_session");
}

#[laravel::test]
async fn solo_entra_json_de_hasta_256_kb(app: Application) -> laravel::Result<()> {
    pc("tok").await?;
    let raw = |tipo: &str, body: String| {
        app.post("/api/v1/report")
            .token("tok")
            .header("content-type", tipo)
            .header("accept", "application/json")
            .body(body)
    };

    raw("application/json", "{".into())
        .await
        .assert_status(422)
        .assert_exact_json(json!({ "message": SIN_JSON }));
    raw("text/plain", "{}".into())
        .await
        .assert_status(422)
        .assert_exact_json(json!({ "message": SIN_JSON }));
    assert_ne!(raw("application/json", "{}".into()).await.status().as_u16(), 413);
    let grande = format!("{{\"note\":\"{}\"}}", "a".repeat(300_000));
    raw("application/json", grande)
        .await
        .assert_status(413)
        .assert_exact_json(json!({
            "message": "El pedido es demasiado grande (más de 256 KB). Mande textos más cortos."
        }));

    Ok(())
}

fn en_produccion() -> Application {
    app::testing::sin_migrar()
        .with_env("APP_ENV", "production")
        .with_env("DATABASE_URL", "sqlite::memory:")
        .create()
}

#[laravel::test(app = en_produccion)]
async fn en_produccion_solo_se_admiten_sus_nombres(app: Application) {
    for host in ["tablero.example", "127.0.0.1:8080", "localhost"] {
        app.get(format!("http://{host}/up")).await.assert_ok();
    }
    app.get("http://otro.example/api/ui/session")
        .await
        .assert_status(400)
        .assert_json_structure(json!(["message"]));
}

fn con_panico() -> Application {
    app::testing::configure()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/panico", async || -> &'static str { panic!("detalle interno") });
            });
        })
        .create()
}

#[laravel::test(app = con_panico)]
async fn un_panico_no_cuenta_nada(app: Application) {
    app.get("/panico")
        .await
        .assert_status(500)
        .assert_exact_json(json!({ "message": "Algo falló en el servidor. Intente de nuevo en un momento." }));
}

#[laravel::test]
async fn el_limite_de_intentos_es_por_ventana(app: Application) {
    app.freeze_second();
    for _ in 0..10 {
        assert_ne!(app.post("/api/v1/login").json(json!({})).await.status().as_u16(), 429);
    }
    app.travel(20.seconds());
    app.post("/api/v1/login")
        .json(json!({}))
        .await
        .assert_status(429)
        .assert_header("retry-after", "40")
        .assert_exact_json(json!({ "message": "Demasiados intentos. Espere un minuto y vuelva a probar." }));
    app.travel(41.seconds());
    assert_ne!(app.post("/api/v1/login").json(json!({})).await.status().as_u16(), 429);
}

#[laravel::test]
async fn la_persona_que_entro_pasa_hasta_que_vence(app: Application) -> laravel::Result<()> {
    assert_eq!((USUARIO, CLAVE), ("persona", "clave-de-prueba"));
    app.freeze_second();
    let cookie = sesion().await?;
    assert_ne!(
        app.get("/api/ui/board").with_session(&cookie).await.status().as_u16(),
        401
    );

    let used = || async { PersonSession::query().first().await.map(|s| s.map(|s| s.last_used_at)) };
    let entro = used().await?;
    app.travel(23.hours());
    assert_ne!(
        app.get("/api/ui/board").with_session(&cookie).await.status().as_u16(),
        401
    );
    assert_eq!(used().await?, entro);
    app.travel(2.hours());
    assert_ne!(
        app.get("/api/ui/board").with_session(&cookie).await.status().as_u16(),
        401
    );
    assert_ne!(used().await?, entro);
    app.travel(32.days());
    app.get("/api/ui/board").with_session(&cookie).await.assert_status(401);

    Ok(())
}

#[laravel::test]
async fn las_fechas_salen_como_en_php(app: Application) -> laravel::Result<()> {
    app.travel_to(
        "2026-12-23T18:00:00.000000Z"
            .parse::<laravel::time::Timestamp>()
            .expect("fecha"),
    );
    assert_eq!(fecha::json(fecha::ahora()), "2026-12-23T18:00:00.000000Z");
    assert_eq!(fecha::json(fecha::ahora_us()), "2026-12-23T18:00:00.000001Z");
    app.travel(1234.milliseconds());
    assert_eq!(fecha::json(fecha::ahora()), "2026-12-23T18:00:01.000000Z");
    assert_eq!(fecha::json(fecha::ahora_us()), "2026-12-23T18:00:01.234001Z");
    assert_eq!(
        fecha::leer("2026-12-23T13:00:00.5-05:00"),
        fecha::leer("2026-12-23 18:00:00.500")
    );
    assert_eq!(fecha::leer("ayer"), None);

    let host = create!(Host {
        machine_id: "m",
        name: "PC",
        cpu_pct: 5.0,
        temp_c: 40.5,
        seen_at: fecha::ahora()
    })
    .await?;
    let json = serde_json::to_value(&host)?;
    assert_eq!((host.margin_mb, host.max_temp), (3072, 85));
    assert_eq!(json["cpu_pct"].to_string(), "5");
    assert_eq!(json["temp_c"], json!(40.5));
    assert_eq!(json["seen_at"], "2026-12-23T18:00:01.000000Z");
    assert_eq!(json["created_at"], "2026-12-23T18:00:01.000000Z");
    assert!(
        json.get("credentials").is_none() && json.get("stations").is_none(),
        "{json}"
    );
    assert_eq!(
        solo(&host, &["id", "seen_at"]),
        json!({ "id": host.id, "seen_at": "2026-12-23T18:00:01.000000Z" })
    );

    let station = puesto(host.id, "api").await?;
    let opcion = Opcion {
        label: "Sí".into(),
        detail: None,
        recommended: true,
    };
    let decision = create!(Decision {
        station_id: station.id,
        key: "k",
        question: "¿k?",
        options: vec![opcion]
    })
    .await?;
    let json = serde_json::to_value(&decision)?;
    assert_eq!(json["created_at"], "2026-12-23T18:00:01.234000Z");
    assert_eq!(
        json["options"],
        json!([{ "label": "Sí", "detail": null, "recommended": true }])
    );
    assert_eq!(json["answered_at"], json!(null));

    let credential = create!(Credential {
        host_id: host.id,
        tool: "codex",
        token_hash: "secreto"
    })
    .await?;
    assert!(serde_json::to_value(&credential)?.get("token_hash").is_none());

    Ok(())
}

/// Los avisos dependen de esto: con la base de pruebas, `after_commit` también corre.
#[laravel::test]
async fn lo_de_despues_de_confirmar_corre_en_las_pruebas(app: Application) -> laravel::Result<()> {
    let corrio = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let marca = corrio.clone();
    db::transaction(async |_| {
        db::after_commit(async move || {
            marca.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        })
        .await?;

        Ok(())
    })
    .await?;
    assert!(corrio.load(std::sync::atomic::Ordering::SeqCst));
    app.get("/up").await.assert_ok();

    Ok(())
}

#[laravel::input]
#[validate(anyone)]
struct Reporte {
    who: Who,
    decisions: Option<Vec<DecisionInput>>,
}

async fn validar(request: Request) -> laravel::Result<&'static str> {
    let data: Reporte = request.validate().await?;
    assert!(data.who.root.starts_with('/') && data.decisions.is_none_or(|d| d.len() < 9));

    Ok("bien")
}

fn con_validacion() -> Application {
    app::testing::configure()
        .with_routing(|routing, _| {
            routing
                .web(|route| {
                    route.post("/validar", validar);
                })
                .api(|route| {
                    route.post("/validar", validar);
                });
        })
        .create()
}

#[laravel::test(app = con_validacion)]
async fn la_validacion_nombra_los_campos(app: Application) {
    let who = json!({ "root": "/demo-app", "section": "api", "session": "s1" });
    let casos = [
        (json!({ "who": { "section": "api", "session": "s1" } }), "who.root"),
        (
            json!({ "who": who, "decisions": [{ "key": "k", "options": [] }] }),
            "decisions.0.question",
        ),
        (
            json!({ "who": { "root": 5, "section": "api", "session": "s1" } }),
            "who.root",
        ),
        (
            json!({ "who": { "root": {}, "section": "api", "session": "s1" } }),
            "who.root",
        ),
    ];
    for (body, campo) in casos {
        for ruta in ["/validar", "/api/validar"] {
            let response = app.post(ruta).header("accept", "text/html").json(body.clone()).await;
            assert!(response.header("location").is_none(), "{ruta} {body}");
            response
                .assert_status(422)
                .assert_exact_json(json!({ "message": format!("Revise estos datos y vuelva a intentar: {campo}.") }));
        }
    }
    app.post("/api/validar").json(json!({ "who": who })).await.assert_ok();
}
