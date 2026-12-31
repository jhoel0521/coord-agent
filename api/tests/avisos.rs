//! Los casos de `PushTest.php` y los de `SecurityTest.php` sobre avisos, y `coord:keys`.
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app::coord::notifier::{self, PushGateway};
use app::coord::settings;
use app::models::{Card, Decision, PushSubscription};
use app::testing::{configure, puesto, sesion};
use laravel::Application;
use laravel::db::{self, Json};
use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const FCM: &str = "https://fcm.googleapis.com/fcm/send/celular";

fn create() -> Application {
    configure().with_env("COORD_TZ", "America/Lima").create()
}

struct World {
    sent: Arc<Mutex<Vec<Value>>>,
    answer: Arc<AtomicU16>,
    gateway: Arc<PushGateway>,
    station: i64,
}

impl World {
    async fn new(app: &Application) -> World {
        at(app, "2026-12-23", "12:00");
        let sent = Arc::new(Mutex::new(Vec::new()));
        let answer = Arc::new(AtomicU16::new(201));
        let (log, code) = (sent.clone(), answer.clone());
        let gateway = app.swap(PushGateway::fake(move |to, json, _| {
            let mut notice: Value = serde_json::from_str(json).unwrap();
            notice["to"] = to.endpoint.clone().into();
            log.lock().unwrap().push(notice);

            Ok(code.load(Ordering::SeqCst))
        }));
        let host = app::testing::pc("1").await.unwrap();
        let station = puesto(host.id, "api").await.unwrap().id;

        World {
            sent,
            answer,
            gateway,
            station,
        }
    }

    /// Un pedido que avisa dentro de una transacción, como los de los agentes.
    async fn happens(&self, app: &Application, steps: &[&str]) -> laravel::Result<()> {
        let done = self.request(app, steps).await;
        self.settle().await;

        done
    }

    async fn settle(&self) {
        tokio::time::timeout(Duration::from_secs(10), self.gateway.idle())
            .await
            .expect("el envío no terminó");
    }

    /// Solo el pedido, sin esperar lo que queda para después de responder.
    async fn request(&self, app: &Application, steps: &[&str]) -> laravel::Result<()> {
        let station = self.station;
        app.scope(async || {
            db::transaction(async |_| {
                for step in steps {
                    match *step {
                        "decision" => notifier::decision_created(&decision(station).await?).await?,
                        "card" => notifier::important_card(&card(station).await?).await?,
                        "back" => notifier::person_is_back().await?,
                        _ => return Err(app::coord::aviso::aviso(500, "se deshace")),
                    }
                }

                Ok(())
            })
            .await
        })
        .await
    }

    fn sent(&self) -> Vec<Value> {
        self.sent.lock().unwrap().clone()
    }

    fn take(&self) -> Vec<Value> {
        std::mem::take(&mut *self.sent.lock().unwrap())
    }
}

/// Hora de Lima (UTC-5).
fn at(app: &Application, day: &str, time: &str) {
    app.travel_to(format!("{day}T{time}:00-05:00").parse::<jiff::Timestamp>().unwrap());
}

async fn decision(station: i64) -> laravel::Result<Decision> {
    let n = Decision::query().count().await? + 1;

    create!(Decision {
        station_id: station,
        key: format!("d{n}"),
        question: format!("¿Pregunta {n}?"),
        options: Json(Vec::new())
    })
    .await
}

async fn card(station: i64) -> laravel::Result<Card> {
    let n = Card::query().count().await? + 1;

    create!(Card {
        station_id: station,
        key: format!("c{n}"),
        col: "done",
        important: true,
        title: format!("Se publicó {n}")
    })
    .await
}

async fn device(n: u16) -> PushSubscription {
    create!(PushSubscription {
        endpoint: format!("https://tablero.example/push/{n}"),
        p256dh: "p",
        auth: "a"
    })
    .await
    .unwrap()
}

async fn devices() -> u64 {
    PushSubscription::query().count().await.unwrap()
}

async fn digest_due() -> bool {
    settings::all().await.unwrap().digest_due
}

#[laravel::test(app = create)]
async fn una_decision_nombra_el_proyecto_y_la_pregunta(app: Application) {
    let world = World::new(&app).await;
    device(1).await;
    world.happens(&app, &["decision"]).await.unwrap();

    let id = Decision::query().first().await.unwrap().unwrap().id;
    assert_eq!(
        world.sent(),
        [json!({
            "title": "Decisión pendiente · demo-app", "body": "¿Pregunta 1?", "url": "/?tab=decisiones",
            "tag": format!("decision-{id}"), "path": "/chats/1", "to": "https://tablero.example/push/1",
        })]
    );
}

#[laravel::test(app = create)]
async fn el_pedido_termina_antes_de_que_salga_el_aviso(app: Application) {
    let world = World::new(&app).await;
    device(1).await;
    world.request(&app, &["decision"]).await.unwrap();
    assert!(world.sent().is_empty());

    world.settle().await;
    assert_eq!(world.sent().len(), 1);
}

#[laravel::test(app = create)]
async fn varias_en_un_pedido_son_un_solo_aviso(app: Application) {
    let world = World::new(&app).await;
    device(1).await;
    world.happens(&app, &["decision"; 5]).await.unwrap();

    let sent = world.take();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["title"], "5 decisiones esperan su respuesta");
    assert_eq!(sent[0]["body"], "demo-app: ¿Pregunta 1?");
    assert_eq!(sent[0]["url"], "/?tab=decisiones");

    Decision::query().delete().await.unwrap();
    world.happens(&app, &["card", "card"]).await.unwrap();
    let sent = world.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["title"], "2 avisos importantes sin leer");
    assert_eq!(sent[0]["url"], "/?tab=tablero");
}

#[laravel::test(app = create)]
async fn una_tarjeta_importante_abre_el_tablero(app: Application) {
    let world = World::new(&app).await;
    device(1).await;
    world.happens(&app, &["card"]).await.unwrap();

    let sent = world.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["title"], "Aviso importante · demo-app");
    assert_eq!(sent[0]["body"], "Se publicó 1");
    assert_eq!(sent[0]["url"], "/?tab=tablero");
}

#[laravel::test(app = create)]
async fn si_la_transaccion_se_deshace_no_se_envia_nada(app: Application) {
    let world = World::new(&app).await;
    device(1).await;
    assert!(world.happens(&app, &["decision", "fail"]).await.is_err());

    assert!(world.sent().is_empty());
}

#[laravel::test(app = create)]
async fn de_noche_silencio_y_un_resumen_con_el_reporte_de_las_ocho(app: Application) {
    let world = World::new(&app).await;
    device(1).await;
    at(&app, "2026-12-23", "23:15");
    world.happens(&app, &["decision"]).await.unwrap();
    world.happens(&app, &["decision"]).await.unwrap();
    assert!(world.sent().is_empty());
    assert!(digest_due().await);

    at(&app, "2026-12-24", "07:58"); // el reporte de las 08:00 puede llegar un poco antes
    world.happens(&app, &["back"]).await.unwrap();
    world.happens(&app, &["back"]).await.unwrap();

    let sent = world.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["title"], "2 decisiones esperan su respuesta");
    assert!(!digest_due().await);
}

#[laravel::test(app = create)]
async fn una_decision_nueva_y_la_vuelta_en_un_pedido_dan_un_aviso(app: Application) {
    let world = World::new(&app).await;
    device(1).await;
    for steps in [["back", "decision"], ["decision", "back"]] {
        at(&app, "2026-12-23", "23:15");
        world.happens(&app, &["decision"]).await.unwrap();
        world.take();

        at(&app, "2026-12-24", "07:59");
        world.happens(&app, &steps).await.unwrap();

        assert_eq!(world.take().len(), 1);
        assert!(!digest_due().await);
    }

    // Sin nada pendiente de la noche, la nueva sale igual: la persona ya volvió.
    world.happens(&app, &["back", "decision"]).await.unwrap();
    assert_eq!(world.sent().len(), 1);
}

#[laravel::test(app = create)]
async fn al_volver_sin_nada_pendiente_no_se_envia(app: Application) {
    let world = World::new(&app).await;
    device(1).await;
    world.happens(&app, &["back"]).await.unwrap();
    at(&app, "2026-12-23", "23:15");
    world.happens(&app, &["decision"]).await.unwrap();
    let mut answered = Decision::query().first().await.unwrap().unwrap();
    update!(answered {
        answer: Some("sí".to_owned())
    })
    .await
    .unwrap();
    at(&app, "2026-12-24", "08:00");
    world.happens(&app, &["back"]).await.unwrap();

    assert!(world.sent().is_empty());
}

#[laravel::test(app = create)]
async fn en_viaje_silencio_todo_el_dia(app: Application) {
    let world = World::new(&app).await;
    device(1).await;
    settings::put("mode", json!("away")).await.unwrap();
    world.happens(&app, &["decision"]).await.unwrap();
    assert!(world.sent().is_empty());

    settings::put("mode", json!("auto")).await.unwrap();
    world.happens(&app, &["back"]).await.unwrap();
    assert_eq!(world.sent().len(), 1);
}

#[laravel::test(app = create)]
async fn los_dispositivos_vencidos_se_borran_y_un_fallo_no_rompe_el_pedido(app: Application) {
    let world = World::new(&app).await;
    device(1).await;
    for gone in [404, 410] {
        device(gone).await;
        world.answer.store(gone, Ordering::SeqCst);
        world.happens(&app, &["decision"]).await.unwrap();
    }
    assert_eq!(devices().await, 0);

    device(1).await;
    world.answer.store(500, Ordering::SeqCst);
    world.happens(&app, &["decision"]).await.unwrap();
    assert_eq!(devices().await, 1);

    let gateway = app.swap(PushGateway::fake(|_, _, _| {
        Err(app::coord::aviso::aviso(500, "sin red"))
    }));
    let world = World { gateway, ..world };
    world.happens(&app, &["decision"]).await.unwrap();
    assert_eq!(devices().await, 1);
}

#[laravel::test(app = create)]
async fn el_envio_para_a_los_cinco_segundos_en_total(app: Application) {
    let limits = Arc::new(Mutex::new(Vec::new()));
    let seen = limits.clone();
    app.swap(PushGateway::fake(move |_, _, limit| {
        seen.lock().unwrap().push(limit);
        std::thread::sleep(Duration::from_millis(1800));

        Ok(0)
    }));
    let mut list = Vec::new();
    for n in 1..=5 {
        list.push(device(n).await);
    }

    notifier::send(&list, &notifier::message("x", "", "", ""))
        .await
        .unwrap();

    let limits = limits.lock().unwrap();
    assert_eq!(limits.len(), 3);
    assert_eq!(limits[0], Duration::from_secs(2));
    assert!(limits[2] < Duration::from_millis(1500));
}

#[laravel::test(app = create)]
async fn la_persona_activa_prueba_y_desactiva_un_dispositivo(app: Application) {
    let world = World::new(&app).await;
    device(1).await; // otro dispositivo: la prueba no le llega
    let person = sesion().await.unwrap();
    let post = async |path: &str, body: Value| app.post(path).with_session(person.clone()).json(body).await;
    let probe = async || post("/api/ui/push/test", json!({ "endpoint": FCM })).await;
    let subscribe = async |endpoint: &str, key: &str| {
        post(
            "/api/ui/push",
            json!({ "endpoint": endpoint, "keys": { "p256dh": key, "auth": "a" } }),
        )
        .await
    };

    probe()
        .await
        .assert_status(404)
        .assert_exact_json(json!({ "message": "Primero active los avisos en este dispositivo y después pruebe." }));
    post("/api/ui/push/test", json!([])).await.assert_status(422);
    post("/api/ui/push", json!({}))
        .await
        .assert_status(422)
        .assert_exact_json(
            json!({ "message": "Revise estos datos y vuelva a intentar: endpoint, keys.p256dh, keys.auth." }),
        );
    post("/api/ui/push", json!({ "endpoint": 5, "keys": "x" }))
        .await
        .assert_status(422)
        .assert_exact_json(
            json!({ "message": "Revise estos datos y vuelva a intentar: endpoint, keys.p256dh, keys.auth." }),
        );
    post(
        "/api/ui/push",
        json!({ "endpoint": FCM, "keys": { "p256dh": "  ", "auth": "a".repeat(256) } }),
    )
    .await
    .assert_status(422)
    .assert_exact_json(json!({ "message": "Revise estos datos y vuelva a intentar: keys.p256dh, keys.auth." }));
    assert!(world.sent().is_empty());
    subscribe("http://tablero.example/x", "p").await.assert_status(422);
    for key in ["uno", "dos"] {
        subscribe(FCM, key)
            .await
            .assert_ok()
            .assert_exact_json(json!({ "ok": true }));
    }
    let saved = PushSubscription::query()
        .filter(PushSubscription::endpoint.eq(FCM.to_owned()))
        .get()
        .await
        .unwrap();
    let keys: Vec<_> = saved.iter().map(|row| row.p256dh.as_str()).collect();
    assert_eq!(keys, ["dos"]);

    at(&app, "2026-12-23", "23:15"); // la prueba sale aunque sea de noche
    probe().await.assert_ok();
    let to: Vec<_> = world.sent().iter().map(|notice| notice["to"].clone()).collect();
    assert_eq!(to, [FCM]);

    world.answer.store(500, Ordering::SeqCst);
    probe().await.assert_status(422);

    app.delete("/api/ui/push")
        .with_session(person.clone())
        .json(json!({ "endpoint": FCM }))
        .await
        .assert_ok();
    assert_eq!(devices().await, 1);
    probe().await.assert_status(404);
}

/// El envío real, sin red: cifrado, claves VAPID y código de respuesta.
#[laravel::test(app = con_claves)]
async fn el_envio_real_cifra_y_devuelve_el_codigo(app: Application) {
    let path = claves();
    app::coord::push::Vapid::generate().save(&path).unwrap();
    let http = client::fake().with("fcm.googleapis.com/*", 410);
    // El punto base de P-256: una clave pública válida cualquiera.
    let device = create!(PushSubscription {
        endpoint: FCM,
        p256dh: "BGsX0fLhLEJH-Lzm5WOkQPJ3A32BLeszoPShOUXYmMKWT-NC4v4af5uO5-tKfA-eFivOM1drMV7Oy7ZAaDe_UfU",
        auth: "BwcHBwcHBwcHBwcHBwcHBw",
    })
    .await
    .unwrap();

    let gateway = app.resolve::<PushGateway>().await;
    let status = gateway
        .deliver(&device, r#"{"title":"secreto"}"#, Duration::from_secs(2))
        .await;
    std::fs::remove_file(&path).unwrap();

    assert_eq!(status.unwrap(), 410);
    http.assert_sent(|request| {
        request.method() == "POST"
            && request.header("content-encoding") == Some("aes128gcm")
            && request
                .header("authorization")
                .is_some_and(|value| value.starts_with("vapid "))
            && !String::from_utf8_lossy(request.body()).contains("secreto")
    });
}

fn claves() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("coord-avisos-vapid-{}.json", std::process::id()))
}

fn con_claves() -> Application {
    configure()
        .with_env("COORD_VAPID_PATH", claves().to_str().unwrap())
        .create()
}

#[laravel::test(app = create)]
async fn los_avisos_solo_van_a_los_servicios_de_los_navegadores(app: Application) {
    let person = sesion().await.unwrap();
    let subscribe = async |endpoint: &str| {
        let body = json!({ "endpoint": endpoint, "keys": { "p256dh": "p", "auth": "a" } });
        app.post("/api/ui/push").with_session(person.clone()).json(body).await
    };

    for bad in [
        "https://tablero.example/x",
        "http://fcm.googleapis.com/x",
        "https://localhost/x",
        "https://fcm.googleapis.com.tablero.example/x",
        "https://tablero.example/fcm.googleapis.com",
        "https://fcm.googleapis.com@tablero.example/x",
        "https://tablero.example\\@fcm.googleapis.com/x",
        "https://fcm.googleapis.com:8443/x",
        "https://push.apple.com.tablero.example/x",
        "https://malpush.apple.com/x",
        "https://fcm.googleapis.com/x\n",
    ] {
        let response = subscribe(bad).await;
        // El salto del final se recorta antes.
        if bad.trim() == bad {
            response
                .assert_status(422)
                .assert_json_path_where("message", |message: String| message.contains("avisos"));
        }
    }
    let saved = PushSubscription::query().get().await.unwrap();
    let saved: Vec<_> = saved.iter().map(|row| row.endpoint.as_str()).collect();
    assert_eq!(saved, ["https://fcm.googleapis.com/x"]);

    for good in [
        "https://updates.push.services.mozilla.com/wpush/v2/x",
        "https://db5p.notify.windows.com/w/?token=x",
        "https://web.push.apple.com/x",
        "https://fcm.googleapis.com:443/y",
    ] {
        subscribe(good).await.assert_ok();
    }
}

#[test]
fn el_texto_largo_se_recorta_como_en_php() {
    let body = |text: String| notifier::message("t", text, "u", "g").body;

    assert_eq!(body("a".repeat(180)), "a".repeat(180));
    assert_eq!(body("a".repeat(181)), format!("{}…", "a".repeat(179)));
    assert_eq!(body("漢".repeat(91)), format!("{}…", "漢".repeat(89)));
}

#[test]
fn coord_keys_crea_las_claves_y_no_toca_las_que_ya_estan() {
    let folder = std::env::temp_dir().join(format!("coord-keys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let data = folder.join("data");
    let run = || {
        // Como en `start.sh`: sin `APP_KEY` y antes de que exista la base.
        let status = std::process::Command::new(env!("CARGO_BIN_EXE_coord-api"))
            .arg("coord:keys")
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .env_remove("APP_KEY")
            .env("APP_ENV", "production")
            .env("DB_CONNECTION", "sqlite")
            .env("DB_DATABASE", data.join("database.sqlite"))
            .env("COORD_VAPID_PATH", data.join("vapid.json"))
            .status()
            .unwrap();
        assert!(status.success());
    };
    let read = |name: &str| std::fs::read_to_string(data.join(name)).unwrap();

    run();
    let (app_key, vapid) = (read("app_key"), read("vapid.json"));
    // 32 bytes en base64: 44 signos con un `=` de relleno.
    let encoded = app_key.strip_prefix("base64:").unwrap();
    assert!(encoded.len() == 44 && encoded.ends_with('=') && !encoded.ends_with("=="));
    app::coord::push::Vapid::load(data.join("vapid.json")).unwrap();

    run();
    assert_eq!((read("app_key"), read("vapid.json")), (app_key.clone(), vapid));
    assert_eq!(std::fs::read_dir(&data).unwrap().count(), 2);

    std::fs::remove_file(data.join("vapid.json")).unwrap();
    run();
    assert_eq!(read("app_key"), app_key);
    app::coord::push::Vapid::load(data.join("vapid.json")).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
}
