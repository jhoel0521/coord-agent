//! El tablero, las PCs, las credenciales y los puestos (BoardTest y parte de SecurityTest y LoginTest).
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use app::coord::fecha;
use app::models::{Card, Credential, Decision, Host, Lease, Opcion, Station};
use app::testing::{CLAVE, USUARIO, agente, muestra, pc, puesto, sesion, who};
use jiff::Timestamp;
use laravel::db;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};

fn en_lima() -> Application {
    app::testing::configure()
        .with_env("COORD_TZ", "America/Lima")
        .with_env("COORD_VAPID_PATH", "storage/app/no-hay.json")
        .create()
}

fn sin_clave() -> Application {
    app::testing::configure().with_env("COORD_ADMIN_PASSWORD", "").create()
}

fn otra_clave() -> Application {
    app::testing::configure()
        .with_env("COORD_ADMIN_PASSWORD", "otra")
        .create()
}

fn con_avisos() -> Application {
    app::testing::configure()
        .with_env("COORD_VAPID_PATH", "storage/app/vapid-tablero.json")
        .create()
}

fn hora(texto: &str) -> Timestamp {
    texto.parse().unwrap()
}

async fn tablero(app: &Application) -> laravel::Result<Value> {
    Ok(app
        .get("/api/ui/board")
        .with_session(sesion().await?)
        .await
        .assert_ok()
        .json())
}

fn filas<'a>(tablero: &'a Value, lista: &str) -> &'a Vec<Value> {
    tablero[lista].as_array().unwrap()
}

fn textos(tablero: &Value, lista: &str, campo: &str) -> Vec<String> {
    let mut textos: Vec<String> = filas(tablero, lista)
        .iter()
        .map(|f| f[campo].as_str().unwrap().into())
        .collect();
    textos.sort();
    textos
}

async fn contar(tabla: &str) -> laravel::Result<u64> {
    db::table(tabla.to_owned()).count().await
}

/// Una reserva puesta a mano, sin pasar por la cola.
async fn reserva(station: &Station, status: &str) -> laravel::Result<Lease> {
    let now = fecha::ahora();
    create!(Lease {
        host_id: station.host_id,
        station_id: station.id,
        label: "e2e",
        ram_mb: 100,
        cpu: 1,
        status,
        ttl_seconds: 90,
        expires_at: now + 1.hour(),
        ended_at: (status == "finished").then_some(now),
    })
    .await
}

#[laravel::test]
async fn entrar_y_salir(app: Application) {
    app.get("/api/ui/session")
        .await
        .assert_ok()
        .assert_exact_json(json!({ "logged_in": false }))
        .assert_cookie_present("XSRF-TOKEN");
    app.get("/api/ui/board").await.assert_status(401);
    let entrar = |user: &str, password: &str| {
        app.post("/api/ui/login")
            .json(json!({ "user": user, "password": password }))
    };
    entrar(USUARIO, "mala").await.assert_status(401);
    entrar("otro", CLAVE).await.assert_status(401);

    let dentro = entrar(USUARIO, CLAVE).await;
    dentro.assert_ok();
    app.get("/api/ui/session")
        .with_cookies_from(&dentro)
        .await
        .assert_exact_json(json!({ "logged_in": true }));
    app.get("/api/ui/board").with_cookies_from(&dentro).await.assert_ok();
    app.post("/api/ui/logout").with_cookies_from(&dentro).await.assert_ok();
    app.get("/api/ui/board")
        .with_cookies_from(&dentro)
        .await
        .assert_status(401);
}

/// La huella de la sesión de quien entró con `CLAVE`.
const HUELLA: &str = "61dd5c1a6bc1205670d29b5a9082ec5db7c5b3c5d0b56ae5d358e64bc0327ea2";

#[laravel::test]
async fn la_sesion_guarda_la_huella_de_la_contrasena(app: Application) -> laravel::Result<()> {
    let entrada = sesion().await?;
    assert_eq!(entrada["person"], HUELLA);
    app.get("/api/ui/board").with_session(entrada).await.assert_ok();

    Ok(())
}

#[laravel::test(app = otra_clave)]
async fn cambiar_la_contrasena_cierra_la_sesion(app: Application) -> laravel::Result<()> {
    // Lo que quedó en la sesión abierta con la contraseña anterior, con un identificador vigente.
    let mut entrada = sesion().await?;
    entrada["person"] = json!(HUELLA);
    app.get("/api/ui/board").with_session(entrada).await.assert_status(401);

    Ok(())
}

#[laravel::test(app = sin_clave)]
async fn sin_contrasena_nadie_entra(app: Application) {
    app.post("/api/ui/login")
        .json(json!({ "user": USUARIO, "password": "x" }))
        .await
        .assert_status(401);
}

#[laravel::test]
async fn cinco_fallos_frenan_esa_ip_un_minuto(app: Application) {
    let entrar = |password: &str, ip: [u8; 4]| {
        app.post("/api/ui/login")
            .with_ip(ip)
            .json(json!({ "user": USUARIO, "password": password }))
    };
    let ip = [203, 0, 113, 8];

    for _ in 0..6 {
        entrar(CLAVE, ip).await.assert_ok(); // los aciertos no cuentan
    }
    for _ in 0..5 {
        entrar("mala", ip).await.assert_status(401);
    }
    let frenado = entrar(CLAVE, ip).await;
    frenado.assert_status(429);
    assert!(frenado.header("retry-after").is_some());
    entrar(CLAVE, [198, 51, 100, 9]).await.assert_ok();
    app.travel(61.seconds());
    entrar(CLAVE, ip).await.assert_ok();
}

#[laravel::test]
async fn una_credencial_de_agente_no_ve_el_tablero(app: Application) {
    app.get("/api/ui/board").token("tok").await.assert_status(403);
}

/// El texto entero: las claves, su orden, los números y las fechas son el contrato con la web.
#[laravel::test(app = en_lima)]
async fn datos_del_tablero(app: Application) -> laravel::Result<()> {
    app.travel_to(hora("2026-12-23T19:05:00Z"));
    let now = fecha::ahora();
    let host = create!(Host {
        machine_id: "m-1",
        name: "PC-1",
        os: "linux",
        ram_total_mb: 64000,
        ram_free_mb: 60000,
        cpu_threads: 32,
        cpu_pct: 5.0,
        temp_c: 40.5,
        seen_at: now,
    })
    .await?;
    let station = create!(Station {
        host_id: host.id,
        root: "/demo-app",
        section: "api",
        project: "demo-app",
        goal: "MVP",
        tool: "claude-code",
        session: "sesion-privada",
        done: 12,
        total: 30,
        reported_at: now,
    })
    .await?;
    // Salen por herramienta, no por orden de llegada.
    let dos = create!(Credential {
        host_id: host.id,
        tool: "codex",
        token_hash: "secreto-2"
    })
    .await?;
    let uno = create!(Credential {
        host_id: host.id,
        tool: "claude-code",
        token_hash: "secreto",
        last_used_at: now
    })
    .await?;
    let card = create!(Card {
        station_id: station.id,
        key: "clave-privada",
        col: "doing",
        title: "Título/ñ",
        important: true,
        referencia: "https://example.com/1",
    })
    .await?;
    let decision = create!(Decision {
        station_id: station.id,
        key: "clave-privada",
        question: "¿Sí?",
        options: vec![Opcion {
            label: "Sí".into(),
            detail: None,
            recommended: true
        }],
        answer: "Sí",
        answered_at: fecha::ahora_us(),
    })
    .await?;
    let lease = reserva(&station, "running").await?;

    let response = app.get("/api/ui/board").with_session(sesion().await?).await;
    response.assert_ok();
    assert_eq!(response.header("content-type"), Some("application/json"));
    assert_eq!(response.header("cache-control"), Some("no-cache, private"));
    let fecha = "\"2026-12-23T19:05:00.000000Z\"";
    let (h, s) = (host.id, station.id);
    let esperado = [
        format!(r#"{{"now":{fecha},"tz":"America/Lima","updated_at":{fecha},"push_key":null,"#),
        r#""clock":{"quiet":false,"mode":"auto","quiet_from":"22:00","quiet_to":"08:00","next":"2026-12-23T19:30:00.000000Z"},"#.to_string(),
        r#""settings":{"project_order":[]},"#.to_string(),
        format!(r#""stations":[{{"id":{s},"host_id":{h},"project":"demo-app","root":"/demo-app","section":"api","tool":"claude-code","#),
        r#""provider":null,"model":null,"profile":null,"branch":null,"goal":"MVP","status":"working","note":null,"#.to_string(),
        format!(r#""done":12,"total":30,"reported_at":{fecha},"late":false,"listening":false,"unread":0,"last_event":null}}],"#),
        format!(r#""cards":[{{"id":{},"station_id":{s},"col":"doing","important":true,"title":"Título/ñ","summary":null,"#, card.id),
        format!(r#""section":null,"eta":null,"ref":"https://example.com/1","read_at":null,"updated_at":{fecha},"event_id":null,"assigned":false,"killed":false}}],"#),
        format!(r#""decisions":[{{"id":{},"station_id":{s},"question":"¿Sí?","context":null,"example":null,"#, decision.id),
        r#""options":[{"label":"Sí","detail":null,"recommended":true}],"urgent":false,"multiple":false,"answer":"Sí","#.to_string(),
        format!(r#""answered_at":"2026-12-23T19:05:00.000001Z","result":null,"applied_at":null,"created_at":{fecha},"event_id":null}}],"messages":[],"#),
        format!(r#""hosts":[{{"id":{h},"name":"PC-1","os":"linux","ram_total_mb":64000,"ram_free_mb":60000,"cpu_threads":32,"#),
        format!(r#""cpu_pct":5,"temp_c":40.5,"margin_mb":3072,"max_temp":85,"seen_at":{fecha},"#),
        format!(r#""credentials":[{{"id":{},"tool":"claude-code","last_used_at":{fecha}}},"#, uno.id),
        format!(r#"{{"id":{},"tool":"codex","last_used_at":null}}]}}],"#, dos.id),
        format!(r#""leases":[{{"id":{},"host_id":{h},"station_id":{s},"sub":null,"label":"e2e","ram_mb":100,"cpu":1,"#, lease.id),
        r#""heavy":false,"status":"running","reason":null,"position":null,"used_mb":null,"peak_mb":null,"#.to_string(),
        r#""exit_code":null,"queued_at":null,"started_at":null,"ended_at":null,"#.to_string(),
        r#""elapsed_s":null,"remaining_s":null,"estimate":"none","advanced_by":null}]}"#.to_string(),
    ]
    .concat();
    assert_eq!(response.text(), esperado);

    Ok(())
}

#[laravel::test(app = con_avisos)]
async fn tablero_vacio_y_con_clave_de_avisos(app: Application) -> laravel::Result<()> {
    let ruta = concat!(env!("CARGO_MANIFEST_DIR"), "/storage/app/vapid-tablero.json");
    // Un clon limpio no trae `storage/`.
    std::fs::create_dir_all(concat!(env!("CARGO_MANIFEST_DIR"), "/storage/app")).unwrap();
    let _ = std::fs::remove_file(ruta);
    let vacio = tablero(&app).await?;
    assert_eq!((&vacio["updated_at"], &vacio["push_key"]), (&Value::Null, &Value::Null));
    for lista in ["stations", "cards", "decisions", "messages", "hosts", "leases"] {
        assert_eq!(vacio[lista], json!([]));
    }

    std::fs::write(ruta, r#"{"publicKey":"publica","privateKey":"privada"}"#).unwrap();
    let response = app.get("/api/ui/board").with_session(sesion().await?).await;
    response.assert_ok();
    std::fs::remove_file(ruta).unwrap();
    assert_eq!(response.json()["push_key"], "publica");
    assert!(!response.text().contains("privada"));

    Ok(())
}

#[laravel::test(app = en_lima)]
async fn agentes_atrasados(app: Application) -> laravel::Result<()> {
    let host = pc("tok").await?;
    let reportado = async |section: &str, status: &str| -> laravel::Result<()> {
        let mut station = puesto(host.id, section).await?;
        update!(station {
            status,
            reported_at: fecha::ahora()
        })
        .await?;
        Ok(())
    };
    app.travel_to(hora("2026-12-23T19:01:00Z"));
    for status in ["working", "waiting", "blocked", "idle", "done"] {
        reportado(status, status).await?;
    }
    app.travel_to(hora("2026-12-23T19:29:00Z"));
    reportado("puntual", "working").await?;
    app.travel_to(hora("2026-12-23T19:36:00Z"));

    let board = tablero(&app).await?;
    let mut tarde: Vec<&str> = filas(&board, "stations")
        .iter()
        .filter(|s| s["late"] == true)
        .map(|s| s["section"].as_str().unwrap())
        .collect();
    tarde.sort();
    assert_eq!(tarde, ["blocked", "waiting", "working"]);

    Ok(())
}

#[laravel::test]
async fn marcar_como_leidas_solo_las_pedidas_y_deshacer(app: Application) -> laravel::Result<()> {
    let host = pc("tok").await?;
    let mine = puesto(host.id, "api").await?;
    let other = puesto(host.id, "web").await?;
    let card = async |station: &Station, key: &str, col: &str, dropped: bool| {
        create!(Card {
            station_id: station.id,
            key,
            col,
            title: key,
            important: true,
            dropped
        })
        .await
    };
    let hecha = card(&mine, "hecha", "done", false).await?;
    let marcha = card(&mine, "marcha", "doing", false).await?;
    let ida = card(&mine, "ida", "todo", true).await?;
    let ajena = card(&other, "ajena", "done", false).await?;
    let ids = [hecha.id, marcha.id, ida.id];

    app.travel(5.minutes());
    let marcar = async |read: bool| -> laravel::Result<()> {
        app.post("/api/ui/cards/read")
            .with_session(sesion().await?)
            .json(json!({ "ids": ids, "read": read }))
            .await
            .assert_ok();
        Ok(())
    };
    marcar(true).await?;
    assert_eq!(textos(&tablero(&app).await?, "cards", "title"), ["ajena", "marcha"]);
    assert!(Card::find_or_fail(ajena.id).await?.read_at.is_none());
    assert_eq!(Card::find_or_fail(marcha.id).await?.updated_at, marcha.updated_at);

    marcar(false).await?;
    assert_eq!(
        textos(&tablero(&app).await?, "cards", "title"),
        ["ajena", "hecha", "ida", "marcha"]
    );

    Ok(())
}

#[laravel::test]
async fn una_pregunta_aplicada_se_ve_un_dia(app: Application) -> laravel::Result<()> {
    let station = puesto(pc("tok").await?.id, "api").await?;
    app.travel_to(hora("2026-12-23T12:00:00Z"));
    for (key, applied_at) in [("pendiente", None), ("aplicada", Some(fecha::ahora()))] {
        create!(Decision {
            station_id: station.id,
            key,
            question: key,
            options: Vec::<Opcion>::new(),
            applied_at
        })
        .await?;
    }

    app.travel_to(hora("2026-12-24T11:59:59Z"));
    assert_eq!(
        textos(&tablero(&app).await?, "decisions", "question"),
        ["aplicada", "pendiente"]
    );
    app.travel_to(hora("2026-12-24T12:00:00Z"));
    assert_eq!(textos(&tablero(&app).await?, "decisions", "question"), ["pendiente"]);

    Ok(())
}

#[laravel::test(app = en_lima)]
async fn pcs_y_ajustes(app: Application) -> laravel::Result<()> {
    let id = pc("tok").await?.id;
    let entrada = sesion().await?;
    let cambiar = |id: i64, body: Value| {
        app.patch(format!("/api/ui/hosts/{id}"))
            .with_session(entrada.clone())
            .json(body)
    };
    let valores = async || -> laravel::Result<(i64, i64)> {
        let host = Host::find_or_fail(id).await?;
        Ok((host.margin_mb, host.max_temp))
    };

    cambiar(id, json!({ "margin_mb": 2048, "max_temp": 90 }))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "ok": true }));
    assert_eq!(valores().await?, (2048, 90));
    cambiar(id, json!({ "margin_mb": "1024" })).await.assert_ok();
    cambiar(id, json!({})).await.assert_ok();
    assert_eq!(valores().await?, (1024, 90));
    for malo in [
        json!({ "margin_mb": null }),
        json!({ "margin_mb": -1 }),
        json!({ "margin_mb": 1048577 }),
        json!({ "margin_mb": "x" }),
        json!({ "max_temp": 24 }),
        json!({ "max_temp": 500 }),
        json!({ "max_temp": 80.5 }),
    ] {
        cambiar(id, malo).await.assert_status(422);
    }
    cambiar(id, json!({ "max_temp": "", "margin_mb": "" }))
        .await
        .assert_status(422)
        .assert_exact_json(json!({
            "message": "Revise estos datos y vuelva a intentar: margin_mb, max_temp."
        }));
    cambiar(999999, json!({ "max_temp": 500 })).await.assert_status(422);
    cambiar(999999, json!({ "max_temp": 90 })).await.assert_not_found();
    assert_eq!(valores().await?, (1024, 90));

    app.travel_to(hora("2026-12-23T15:10:00Z"));
    let ajustar = async |mode: &str, from: &str| -> laravel::Result<_> {
        Ok(app
            .put("/api/ui/settings")
            .with_session(sesion().await?)
            .json(json!({ "mode": mode, "quiet_from": from, "quiet_to": "07:00" }))
            .await)
    };
    ajustar("away", "23:00").await?.assert_ok();
    let clock = tablero(&app).await?["clock"].clone();
    assert_eq!(
        clock,
        json!({ "quiet": true, "mode": "away", "quiet_from": "23:00", "quiet_to": "07:00", "next": "2026-12-23T16:00:00.000000Z" })
    );
    ajustar("auto", "25:00").await?.assert_status(422);

    Ok(())
}

#[laravel::test]
async fn sin_una_consulta_por_puesto_ni_por_pc(app: Application) -> laravel::Result<()> {
    let consultas = Arc::new(AtomicUsize::new(0));
    let cuenta = consultas.clone();
    db::listen(move |_| {
        cuenta.fetch_add(1, Ordering::SeqCst);
    });
    let medir = async || -> laravel::Result<usize> {
        let entrada = sesion().await?;
        let antes = consultas.load(Ordering::SeqCst);
        app.get("/api/ui/board").with_session(entrada).await.assert_ok();
        Ok(consultas.load(Ordering::SeqCst) - antes)
    };

    puesto(pc("tok").await?.id, "api").await?;
    let una = medir().await?;
    assert!(una > 0);
    for section in ["web", "cli", "docs"] {
        puesto(pc(section).await?.id, section).await?;
    }
    assert_eq!(medir().await?, una);

    Ok(())
}

#[laravel::test]
async fn revocar_una_herramienta_no_afecta_a_las_demas_y_la_pc_sin_nada_se_borra(
    app: Application,
) -> laravel::Result<()> {
    let host = pc("tok").await?;
    create!(Credential {
        host_id: host.id,
        tool: "codex",
        token_hash: "otro"
    })
    .await?;
    let claude = Credential::query()
        .filter(Credential::tool.eq("claude-code"))
        .first_or_fail()
        .await?
        .id;
    let codex = Credential::query()
        .filter(Credential::tool.eq("codex"))
        .first_or_fail()
        .await?
        .id;
    let entrada = sesion().await?;
    let quitar = |id: i64| {
        app.delete(format!("/api/ui/credentials/{id}"))
            .with_session(entrada.clone())
    };

    quitar(claude)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "ok": true }));
    app.get("/api/v1/status").token("tok").await.assert_status(401);
    assert_eq!(contar("hosts").await?, 1);

    quitar(codex).await.assert_ok();
    assert_eq!(contar("hosts").await?, 0);
    quitar(codex).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn revocar_libera_las_reservas_y_conserva_los_puestos(app: Application) -> laravel::Result<()> {
    let host = pc("tok").await?;
    let mine = puesto(host.id, "api").await?;
    let mut other = puesto(host.id, "web").await?;
    update!(other { tool: "codex" }).await?;
    create!(Credential {
        host_id: host.id,
        tool: "codex",
        token_hash: "otro"
    })
    .await?;
    let marcha = reserva(&mine, "running").await?;
    let cola = reserva(&mine, "queued").await?;
    let ajena = reserva(&other, "running").await?;
    let claude = Credential::query()
        .filter(Credential::tool.eq("claude-code"))
        .first_or_fail()
        .await?
        .id;

    app.delete(format!("/api/ui/credentials/{claude}"))
        .with_session(sesion().await?)
        .await
        .assert_ok();

    assert_eq!((contar("hosts").await?, contar("stations").await?), (1, 2));
    for id in [marcha.id, cola.id] {
        let lease = Lease::find_or_fail(id).await?;
        assert_eq!(
            (lease.status.as_str(), lease.reason.as_deref()),
            ("cancelled", Some("La persona quitó el puesto"))
        );
    }
    assert_eq!(Lease::find_or_fail(ajena.id).await?.status, "running");

    Ok(())
}

#[laravel::test]
async fn quitar_el_ultimo_puesto_de_una_pc_sin_credenciales_la_oculta(app: Application) -> laravel::Result<()> {
    let host = create!(Host {
        machine_id: "m-9",
        name: "PC-9"
    })
    .await?;
    let a = puesto(host.id, "api").await?.id;
    let b = puesto(host.id, "web").await?.id;
    let entrada = sesion().await?;
    let quitar = |id: i64| {
        app.delete(format!("/api/ui/stations/{id}"))
            .with_session(entrada.clone())
    };

    quitar(a).await.assert_ok().assert_exact_json(json!({ "ok": true }));
    assert_eq!(contar("hosts").await?, 1);
    quitar(a).await.assert_not_found();
    quitar(b).await.assert_ok();
    // Queda en la base, porque sus chats se conservan, pero no en el tablero.
    assert_eq!((contar("hosts").await?, contar("stations").await?), (1, 2));
    let tablero = tablero(&app).await?;
    assert_eq!((&tablero["hosts"], &tablero["stations"]), (&json!([]), &json!([])));
    app.get(format!("/api/ui/hosts/{}", host.id))
        .with_session(entrada.clone())
        .await
        .assert_not_found();
    app.patch(format!("/api/ui/hosts/{}", host.id))
        .with_session(entrada)
        .json(json!({ "margin_mb": 1000 }))
        .await
        .assert_not_found();

    Ok(())
}

fn reporte(host: Value) -> Value {
    json!({ "who": who("api"), "status": "working", "done": 0, "total": 0, "cards": [], "host": host })
}

fn inicio(section: &str, host: Value) -> Value {
    json!({ "who": who(section), "project": "demo-app", "goal": "MVP", "take": false, "host": host })
}

fn pedido_de_reserva() -> Value {
    json!({ "who": who("api"), "label": "x", "ram_mb": 100, "cpu": 1, "host": muestra() })
}

#[laravel::test]
async fn datos_imposibles_de_la_pc_no_tumban_el_tablero(app: Application) -> laravel::Result<()> {
    pc("tok").await?;
    agente(&app, "start", "tok", inicio("api", muestra()))
        .await
        .assert_successful();

    for (campo, malo) in [
        ("temp_c", json!("1e999")),
        ("temp_c", json!(-51)),
        ("cpu_pct", json!(101)),
        ("cpu_pct", json!("1e999")),
        ("ram_free_mb", json!("1e999")),
    ] {
        let mut host = muestra();
        host[campo] = malo;
        agente(&app, "report", "tok", reporte(host.clone()))
            .await
            .assert_status(422);
        agente(&app, "start", "tok", inicio("api", host.clone()))
            .await
            .assert_status(422);
        let mut lease = pedido_de_reserva();
        lease["host"] = host;
        agente(&app, "leases", "tok", lease).await.assert_status(422);
    }
    app.post("/api/v1/report")
        .token("tok")
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body(r#"{"who":{"root":"/demo-app","section":"api","session":"s1"},"status":"working","done":0,"total":0,"cards":[],"host":{"temp_c":1e999}}"#)
        .await
        .assert_status(422);
    tablero(&app).await?;

    Ok(())
}

#[laravel::test]
async fn tope_de_puestos_por_pc(app: Application) -> laravel::Result<()> {
    let host = pc("tok").await?;
    for i in 1..=99 {
        puesto(host.id, &format!("s{i}")).await?;
    }
    agente(&app, "start", "tok", inicio("api", muestra()))
        .await
        .assert_successful();
    let lleno = agente(&app, "start", "tok", inicio("uno-mas", muestra())).await;
    lleno.assert_status(422);
    assert!(lleno.json()["message"].as_str().unwrap().contains("100 puestos"));
    agente(&app, "start", "tok", inicio("api", muestra()))
        .await
        .assert_successful();
    assert_eq!(contar("stations").await?, 100);

    // Uno archivado deja su lugar, y para volver también tiene que haber cupo.
    let archivado = Station::query()
        .filter(Station::section.eq("s1"))
        .first()
        .await?
        .expect("el puesto");
    app.delete(format!("/api/ui/stations/{}", archivado.id))
        .with_session(sesion().await?)
        .await
        .assert_ok();
    agente(&app, "start", "tok", inicio("uno-mas", muestra()))
        .await
        .assert_successful();
    agente(&app, "start", "tok", inicio("s1", muestra()))
        .await
        .assert_status(422);

    Ok(())
}

#[laravel::test]
async fn tampoco_las_reservas(app: Application) -> laravel::Result<()> {
    let station = puesto(pc("tok").await?.id, "api").await?;
    let primera = reserva(&station, "finished").await?.id;
    for _ in 1..130 {
        reserva(&station, "finished").await?;
    }
    for _ in 0..99 {
        reserva(&station, "queued").await?;
    }
    agente(&app, "leases", "tok", pedido_de_reserva())
        .await
        .assert_created();
    agente(&app, "leases", "tok", pedido_de_reserva())
        .await
        .assert_status(422);

    let board = tablero(&app).await?;
    let leases = filas(&board, "leases");
    assert_eq!(leases.len(), 200);
    let terminada = leases
        .iter()
        .filter(|l| l["status"] == "finished")
        .filter_map(|l| l["id"].as_i64())
        .min();
    assert_eq!(terminada, Some(primera + 30));

    Ok(())
}

/// Una PC con sus topes: 100 puestos con 112 tarjetas de texto largo, más preguntas y reservas. La
/// respuesta sale por partes y tiene que ser un JSON entero.
#[laravel::test]
async fn con_los_topes_de_una_pc_llega_entero(app: Application) -> laravel::Result<()> {
    let host = pc("tok").await?;
    let grande = "𝔸".repeat(2000);
    for numero in 0..100 {
        let station = puesto(host.id, &format!("s{numero:03}")).await?;
        let filas: Vec<_> = (0..112)
            .map(|i| {
                laravel::db::values! {
                    station_id: station.id, key: format!("k{i}"), col: "todo", title: "𝔸".repeat(120),
                    summary: grande.clone(), position: i, important: false, dropped: false
                }
            })
            .collect();
        laravel::db::table("cards").insert(filas).await?;
    }

    let respuesta = app.get("/api/ui/board").with_session(sesion().await?).await;
    respuesta.assert_ok().assert_header("content-type", "application/json");
    let json = respuesta.json();
    assert_eq!(json["stations"].as_array().map(Vec::len), Some(100));
    assert_eq!(json["cards"].as_array().map(Vec::len), Some(11_200));
    assert_eq!(json["hosts"].as_array().map(Vec::len), Some(1));
    assert!(json["leases"].as_array().is_some_and(Vec::is_empty));

    Ok(())
}

#[laravel::test]
async fn trae_el_orden_de_proyectos_y_las_preguntas_multiples(app: Application) -> laravel::Result<()> {
    let station = puesto(pc("tok").await?.id, "api").await?;
    create!(Decision {
        station_id: station.id,
        key: "k",
        question: "¿Cuáles?",
        options: vec![Opcion {
            label: "A".into(),
            detail: None,
            recommended: false
        }],
        multiple: true,
    })
    .await?;
    assert_eq!(tablero(&app).await?["settings"], json!({ "project_order": [] }));

    app.put("/api/ui/project-order")
        .with_session(sesion().await?)
        .json(json!({ "projects": ["demo-app", "otro"] }))
        .await
        .assert_ok();

    let tablero = tablero(&app).await?;
    assert_eq!(tablero["settings"], json!({ "project_order": ["demo-app", "otro"] }));
    assert_eq!(filas(&tablero, "decisions")[0]["multiple"], true);

    Ok(())
}

#[laravel::test]
async fn quien_escucha_se_ve_15_segundos(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let host = pc("tok").await?;
    puesto(host.id, "api").await?;
    puesto(host.id, "web").await?;
    let escuchan = async || -> laravel::Result<Vec<bool>> {
        // Van por sección: `api` y `web`.
        let tablero = tablero(&app).await?;
        Ok(filas(&tablero, "stations")
            .iter()
            .map(|s| s["listening"] == true)
            .collect())
    };
    let preguntar = async |extra: Value| {
        let mut body = json!({ "who": who("api") });
        if extra != Value::Null {
            body["listening"] = extra;
        }
        agente(&app, "answers", "tok", body).await.assert_ok();
    };

    // Un `coord answers` común no es escuchar.
    preguntar(Value::Null).await;
    preguntar(json!(false)).await;
    assert_eq!(escuchan().await?, [false, false]);

    preguntar(json!(true)).await;
    assert_eq!(escuchan().await?, [true, false]);
    app.travel(14.seconds());
    assert_eq!(escuchan().await?, [true, false]);
    app.travel(2.seconds());
    assert_eq!(escuchan().await?, [false, false]);

    Ok(())
}
