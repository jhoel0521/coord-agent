//! Conectar PCs y entrar: `LoginTest.php`, y lo de `SecurityTest.php` y `BoardTest.php` sobre
//! códigos, sesiones, CSRF y límites.
use app::coord::fecha;
use app::models::{Credential, Host, Lease, LoginRequest, PersonSession, Station};
use app::testing::{CLAVE, USUARIO, puesto, sesion};
use hmac::{Hmac, KeyInit, Mac};
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};
use sha2::Sha256;

const MALA_ENTRADA: &str = "El usuario o la contraseña no son correctos.";
const FRENADO: &str = "Demasiados intentos. Espere un minuto y vuelva a probar.";
const CADUCADA: &str = "La página caducó. Recárguela e intente de nuevo.";
const SIN_SESION: &str = "Inicie sesión para continuar.";

fn pedido(over: Value) -> Value {
    let mut body = json!({ "machine_id": "m-1", "host_name": "PC-1", "os": "Windows", "tool": "claude-code" });
    for (key, value) in over.as_object().expect("un objeto") {
        body[key] = value.clone();
    }
    body
}

async fn ask(app: &Application, over: Value) -> Value {
    let response = app.post("/api/v1/login").json(pedido(over)).await;
    response.assert_created();
    response.json()
}

fn texto(value: &Value) -> String {
    value.as_str().expect("un texto").to_owned()
}

async fn responder(app: &Application, code: &str, approve: Value) -> laravel::Result<TestResponse> {
    Ok(app
        .post(format!("/api/ui/logins/{code}"))
        .with_session(sesion().await?)
        .json(json!({ "approve": approve }))
        .await)
}

async fn ver(app: &Application, code: &str) -> laravel::Result<TestResponse> {
    Ok(app
        .get(format!("/api/ui/logins/{code}"))
        .with_session(sesion().await?)
        .await)
}

async fn poll(app: &Application, device_code: &Value) -> TestResponse {
    app.post("/api/v1/login/token")
        .json(json!({ "device_code": device_code }))
        .await
}

async fn connect(app: &Application, over: Value) -> laravel::Result<String> {
    let login = ask(app, over).await;
    responder(app, &texto(&login["user_code"]), json!(true))
        .await?
        .assert_ok();
    let response = poll(app, &login["device_code"]).await;
    response.assert_ok();

    Ok(texto(&response.json()["token"]))
}

async fn ping(app: &Application, token: &str) -> TestResponse {
    app.get("/api/v1/status").token(token).await
}

async fn entrar(app: &Application, user: &str, password: &str, ip: [u8; 4]) -> TestResponse {
    app.post("/api/ui/login")
        .with_ip(ip)
        .json(json!({ "user": user, "password": password }))
        .await
}

async fn logged_in(app: &Application, cookie: &TestResponse, expected: bool) {
    app.get("/api/ui/session")
        .with_cookies_from(cookie)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "logged_in": expected }));
}

async fn entradas() -> laravel::Result<usize> {
    Ok(PersonSession::query().get().await?.len())
}

const IP: [u8; 4] = [203, 0, 113, 8];

#[laravel::test]
async fn el_login_aprobado_entrega_el_token_una_sola_vez(app: Application) -> laravel::Result<()> {
    let login = ask(&app, json!({})).await;
    let code = texto(&login["user_code"]);
    let letras = "BCDFGHJKLMNPQRSTVWXZ23456789";
    assert!(
        code.len() == 9
            && code
                .chars()
                .enumerate()
                .all(|(i, c)| if i == 4 { c == '-' } else { letras.contains(c) }),
        "{code}"
    );
    assert_eq!(texto(&login["device_code"]).len(), 64);
    assert_eq!(
        login["verify_url"],
        format!("https://tablero.example/activar?codigo={code}")
    );
    assert_eq!((&login["interval"], &login["expires_in"]), (&json!(3), &json!(600)));
    poll(&app, &login["device_code"])
        .await
        .assert_status(202)
        .assert_exact_json(json!({ "message": "Falta que la persona apruebe el código." }));

    responder(&app, &code, json!(true))
        .await?
        .assert_ok()
        .assert_exact_json(json!({ "ok": true }));
    let response = poll(&app, &login["device_code"]).await;
    response
        .assert_ok()
        .assert_json(json!({ "host": "PC-1", "tool": "claude-code" }));
    let token = texto(&response.json()["token"]);
    poll(&app, &login["device_code"])
        .await
        .assert_status(410)
        .assert_exact_json(json!({ "message": "El código venció o ya se usó. Corra «coord login» otra vez." }));
    ping(&app, &token).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn la_base_no_guarda_nada_que_sirva_para_conectarse(app: Application) -> laravel::Result<()> {
    let login = ask(&app, json!({})).await;
    responder(&app, &texto(&login["user_code"]), json!(true))
        .await?
        .assert_ok();
    let token = texto(&poll(&app, &login["device_code"]).await.json()["token"]);

    let guardado: Vec<String> = Credential::query()
        .get()
        .await?
        .iter()
        .map(|c| c.token_hash.clone())
        .chain(
            LoginRequest::query()
                .get()
                .await?
                .iter()
                .map(|l| l.device_code_hash.clone()),
        )
        .collect();
    assert_eq!(guardado.len(), 2);
    assert!(!guardado.contains(&token) && !guardado.contains(&texto(&login["device_code"])));

    Ok(())
}

#[laravel::test]
async fn rechazado_y_vencido(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let rejected = ask(&app, json!({})).await;
    responder(&app, &texto(&rejected["user_code"]), json!(false))
        .await?
        .assert_ok();
    poll(&app, &rejected["device_code"])
        .await
        .assert_status(403)
        .assert_exact_json(json!({ "message": "La persona rechazó la conexión." }));

    let late = ask(&app, json!({})).await;
    let code = texto(&late["user_code"]);
    app.travel(10.minutes());
    poll(&app, &late["device_code"]).await.assert_status(202);
    app.travel(1.minute());
    poll(&app, &late["device_code"]).await.assert_status(410);
    responder(&app, &code, json!(true))
        .await?
        .assert_status(410)
        .assert_exact_json(json!({ "message": "El código venció. Pida al agente que empiece de nuevo." }));
    ver(&app, &code).await?.assert_status(410);
    assert!(Credential::query().get().await?.is_empty());

    // Pedir otro código limpia los vencidos.
    ask(&app, json!({})).await;
    assert_eq!(LoginRequest::query().get().await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn la_pantalla_dice_quien_pide_y_avisa_si_la_pc_es_nueva_o_repite_nombre(
    app: Application,
) -> laravel::Result<()> {
    app.freeze_second();
    let first = ask(&app, json!({ "profile": "trabajo" })).await;
    let code = texto(&first["user_code"]);
    app.get(format!("/api/ui/logins/{code}"))
        .await
        .assert_status(401)
        .assert_exact_json(json!({ "message": SIN_SESION }));
    ver(&app, &code.to_lowercase())
        .await?
        .assert_ok()
        .assert_exact_json(json!({
            "host_name": "PC-1", "os": "Windows", "tool": "claude-code", "profile": "trabajo",
            "created_at": fecha::json(fecha::ahora()), "pc": "new",
        }));
    responder(&app, &code, json!("1")).await?.assert_ok();
    poll(&app, &first["device_code"]).await.assert_ok();
    responder(&app, &code, json!(false))
        .await?
        .assert_status(409)
        .assert_exact_json(json!({ "message": "Este código ya fue respondido." }));

    let known = ask(&app, json!({ "tool": "codex" })).await;
    ver(&app, &texto(&known["user_code"]))
        .await?
        .assert_json(json!({ "pc": "known", "profile": null }));
    let other = ask(&app, json!({ "machine_id": "m-2" })).await;
    ver(&app, &texto(&other["user_code"]))
        .await?
        .assert_json(json!({ "pc": "name_taken" }));
    responder(&app, &texto(&other["user_code"]), json!(1))
        .await?
        .assert_ok();
    poll(&app, &other["device_code"]).await.assert_ok();
    assert_eq!(Host::query().get().await?.len(), 2);

    Ok(())
}

#[laravel::test]
async fn avisa_el_nombre_repetido_aunque_la_pc_ya_sea_conocida(app: Application) -> laravel::Result<()> {
    create!(Host {
        machine_id: "m-1",
        name: "PC-1"
    })
    .await?;
    create!(Host {
        machine_id: "m-2",
        name: "PC-2"
    })
    .await?;
    // La PC conocida m-2 ahora dice llamarse como la primera.
    let taken = ask(&app, json!({ "machine_id": "m-2" })).await;
    ver(&app, &texto(&taken["user_code"]))
        .await?
        .assert_json(json!({ "pc": "name_taken" }));
    let same = ask(&app, json!({ "machine_id": "m-2", "host_name": "PC-2" })).await;
    ver(&app, &texto(&same["user_code"]))
        .await?
        .assert_json(json!({ "pc": "known" }));

    Ok(())
}

#[laravel::test]
async fn aprobar_otra_vez_la_misma_pc_y_herramienta_reemplaza_la_credencial(app: Application) -> laravel::Result<()> {
    let old = connect(&app, json!({ "profile": "trabajo" })).await?;
    let codex = connect(&app, json!({ "tool": "codex" })).await?;
    let mut host = Host::query().first().await?.expect("la PC");
    laravel::model::update!(host {
        margin_mb: 5000,
        max_temp: 70
    })
    .await?;
    let new = connect(&app, json!({ "host_name": "PC-nueva", "os": "linux" })).await?;

    ping(&app, &old).await.assert_unauthorized();
    ping(&app, &new).await.assert_ok();
    ping(&app, &codex).await.assert_ok();
    let hosts = Host::query().get().await?;
    assert_eq!((hosts.len(), Credential::query().get().await?.len()), (1, 2));
    let host = &hosts[0];
    assert_eq!(
        (host.name.as_str(), host.os.as_deref(), host.margin_mb, host.max_temp),
        ("PC-nueva", Some("linux"), 5000, 70)
    );
    let claude = Credential::query()
        .filter(Credential::tool.eq("claude-code"))
        .first()
        .await?
        .expect("la credencial");
    assert_eq!(claude.profile, None);

    Ok(())
}

#[laravel::test]
async fn revocar_una_herramienta_no_afecta_a_las_demas_y_la_pc_sin_nada_se_borra(
    app: Application,
) -> laravel::Result<()> {
    let claude = connect(&app, json!({})).await?;
    let codex = connect(&app, json!({ "tool": "codex" })).await?;
    let ids: Vec<i64> = Credential::query().get().await?.iter().map(|c| c.id).collect();
    let (a, b) = (ids[0].min(ids[1]), ids[0].max(ids[1]));
    let revoke = async |id: i64| -> laravel::Result<TestResponse> {
        Ok(app
            .delete(format!("/api/ui/credentials/{id}"))
            .with_session(sesion().await?)
            .await)
    };

    revoke(a).await?.assert_ok();
    ping(&app, &claude).await.assert_unauthorized();
    ping(&app, &codex).await.assert_ok();
    assert_eq!(Host::query().get().await?.len(), 1);

    revoke(b).await?.assert_ok();
    assert!(Host::query().get().await?.is_empty());
    revoke(b).await?.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn revocar_libera_las_reservas_y_conserva_los_puestos(app: Application) -> laravel::Result<()> {
    connect(&app, json!({})).await?;
    let credential = Credential::query().first().await?.expect("la credencial");
    let station = puesto(credential.host_id, "api").await?;
    create!(Lease {
        host_id: credential.host_id,
        station_id: station.id,
        label: "e2e",
        ram_mb: 100,
        status: "running".to_owned(),
        ttl_seconds: 90,
        expires_at: fecha::ahora() + 1.minute(),
    })
    .await?;

    app.delete(format!("/api/ui/credentials/{}", credential.id))
        .with_session(sesion().await?)
        .await
        .assert_ok();
    assert_eq!(
        (Host::query().get().await?.len(), Station::query().get().await?.len()),
        (1, 1)
    );
    let lease = Lease::query().first().await?;
    assert!(lease.is_none_or(|l| l.status != "queued" && l.status != "running"));

    Ok(())
}

#[laravel::test]
async fn quitar_el_ultimo_puesto_de_una_pc_sin_credenciales_la_oculta(app: Application) -> laravel::Result<()> {
    let host = create!(Host {
        machine_id: "m-9",
        name: "PC-9"
    })
    .await?;
    let a = puesto(host.id, "api").await?;
    let b = puesto(host.id, "web").await?;

    app.delete(format!("/api/ui/stations/{}", a.id))
        .with_session(sesion().await?)
        .await
        .assert_ok();
    assert_eq!(Host::query().get().await?.len(), 1);
    app.delete(format!("/api/ui/stations/{}", b.id))
        .with_session(sesion().await?)
        .await
        .assert_ok();
    assert!(Host::find_or_fail(host.id).await?.hidden_at.is_some());

    Ok(())
}

#[laravel::test]
async fn los_campos_malos_salen_todos_y_en_orden(app: Application) {
    let revise = |campos: &str| json!({ "message": format!("Revise estos datos y vuelva a intentar: {campos}.") });
    let todos = "machine_id, host_name, os, tool";
    app.post("/api/v1/login")
        .json(json!({}))
        .await
        .assert_status(422)
        .assert_exact_json(revise(todos));
    app.post("/api/v1/login")
        .json(json!({ "machine_id": 1, "host_name": 2, "os": 3, "tool": 4, "profile": 5 }))
        .await
        .assert_status(422)
        .assert_exact_json(revise("machine_id, host_name, os, tool, profile"));
    app.post("/api/v1/login")
        .json(json!({ "machine_id": "   ", "host_name": "", "os": null, "tool": ["x"] }))
        .await
        .assert_exact_json(revise(todos));
    let largo = |n: usize| "ñ".repeat(n);
    app.post("/api/v1/login")
        .json(json!({ "machine_id": largo(256), "host_name": largo(121), "os": largo(121), "tool": largo(121), "profile": largo(2001) }))
        .await
        .assert_exact_json(revise("machine_id, host_name, os, tool, profile"));
    // Los largos cuentan caracteres, y lo recortado no cuenta.
    app.post("/api/v1/login")
        .json(json!({ "machine_id": largo(255), "host_name": format!("  {}  ", largo(120)), "os": "a", "tool": "b", "profile": " " }))
        .await
        .assert_created();

    for body in [
        json!({}),
        json!({ "device_code": 7 }),
        json!({ "device_code": "a".repeat(256) }),
    ] {
        app.post("/api/v1/login/token")
            .json(body)
            .await
            .assert_status(422)
            .assert_exact_json(revise("device_code"));
    }
}

#[laravel::test]
async fn aprobar_exige_un_booleano_antes_de_buscar_el_codigo(app: Application) -> laravel::Result<()> {
    for approve in [json!(null), json!("si"), json!(5), json!("true"), json!("on")] {
        responder(&app, "ZZZZ-9999", approve)
            .await?
            .assert_status(422)
            .assert_exact_json(json!({ "message": "Revise estos datos y vuelva a intentar: approve." }));
    }
    let no_existe = json!({ "message": "Ese código no existe. Compárelo con el que muestra la terminal." });
    responder(&app, "ZZZZ-9999", json!(true))
        .await?
        .assert_not_found()
        .assert_exact_json(&no_existe);
    ver(&app, "ZZZZ-9999")
        .await?
        .assert_not_found()
        .assert_exact_json(&no_existe);

    let login = ask(&app, json!({})).await;
    responder(&app, &texto(&login["user_code"]), json!("0"))
        .await?
        .assert_ok();
    poll(&app, &login["device_code"]).await.assert_status(403);

    Ok(())
}

#[laravel::test]
async fn limites_de_pedidos(app: Application) {
    app.freeze_second();
    let mut login = Value::Null;
    for _ in 0..10 {
        login = ask(&app, json!({})).await;
    }
    app.post("/api/v1/login")
        .json(json!({}))
        .await
        .assert_status(429)
        .assert_header("retry-after", "60");

    // Por IP: inventar un código en cada pedido no abre un contador nuevo.
    for i in 0..60 {
        let code = if i % 2 == 1 {
            login["device_code"].clone()
        } else {
            json!(format!("inventado-{i}"))
        };
        poll(&app, &code)
            .await
            .assert_status(if i % 2 == 1 { 202 } else { 410 });
    }
    poll(&app, &json!("otro-inventado"))
        .await
        .assert_status(429)
        .assert_header("retry-after", "60");
}

#[laravel::test]
async fn una_ip_inventada_no_evita_el_limite(app: Application) {
    app.freeze_second();
    let desde = async |peer: [u8; 4], forwarded: String| {
        app.post("/api/v1/login")
            .with_ip(peer)
            .header("x-forwarded-for", forwarded)
            .json(json!({}))
            .await
    };
    // Un cliente directo: su cabecera no vale.
    for i in 0..10 {
        desde([8, 8, 8, 8], format!("9.9.9.{i}")).await.assert_status(422);
    }
    desde([8, 8, 8, 8], "9.9.9.99".into()).await.assert_status(429);
    // Detrás del proxy propio: cuenta la última IP pública, no la que el cliente puso delante.
    for i in 0..10 {
        desde([10, 0, 0, 1], format!("9.9.9.{i}, 1.1.1.1"))
            .await
            .assert_status(422);
    }
    desde([10, 0, 0, 1], "9.9.9.99, 1.1.1.1".into())
        .await
        .assert_status(429);
    desde([10, 0, 0, 1], "1.0.0.1".into()).await.assert_status(422);
}

#[laravel::test]
async fn entrar_y_salir(app: Application) -> laravel::Result<()> {
    app.get("/api/ui/session")
        .await
        .assert_ok()
        .assert_exact_json(json!({ "logged_in": false }))
        .assert_cookie_present("XSRF-TOKEN");
    for (user, password) in [(USUARIO, "mala"), ("otro", CLAVE)] {
        entrar(&app, user, password, IP)
            .await
            .assert_status(401)
            .assert_exact_json(json!({ "message": MALA_ENTRADA }));
    }
    assert_eq!(entradas().await?, 0);

    let dentro = entrar(&app, USUARIO, CLAVE, IP).await;
    dentro
        .assert_ok()
        .assert_exact_json(json!({ "logged_in": true }))
        .assert_cookie_present("coord_session");
    logged_in(&app, &dentro, true).await;
    app.get("/api/ui/board").with_cookies_from(&dentro).await.assert_ok();
    let fuera = app.post("/api/ui/logout").with_cookies_from(&dentro).await;
    fuera.assert_ok().assert_exact_json(json!({ "logged_in": false }));
    logged_in(&app, &fuera, false).await;
    app.get("/api/ui/board")
        .with_cookies_from(&fuera)
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn una_copia_de_la_cookie_no_sirve_despues_de_salir(app: Application) -> laravel::Result<()> {
    let phone = entrar(&app, USUARIO, CLAVE, IP).await;
    let laptop = entrar(&app, USUARIO, CLAVE, IP).await;
    logged_in(&app, &phone, true).await;

    app.post("/api/ui/logout").with_cookies_from(&phone).await.assert_ok();
    logged_in(&app, &phone, false).await;
    logged_in(&app, &laptop, true).await;
    assert_eq!(entradas().await?, 1);
    app.get("/api/ui/session")
        .cookie("coord_session", "abc")
        .await
        .assert_exact_json(json!({ "logged_in": false }));

    Ok(())
}

#[laravel::test]
async fn entrar_otra_vez_abre_una_sesion_nueva(app: Application) -> laravel::Result<()> {
    let first = entrar(&app, USUARIO, CLAVE, IP).await;
    let again = app
        .post("/api/ui/login")
        .with_cookies_from(&first)
        .json(json!({ "user": USUARIO, "password": CLAVE }))
        .await;
    again.assert_ok();
    assert_ne!(first.cookie("XSRF-TOKEN"), again.cookie("XSRF-TOKEN"));
    logged_in(&app, &first, false).await;
    logged_in(&app, &again, true).await;
    assert_eq!(entradas().await?, 1);

    Ok(())
}

#[laravel::test]
async fn las_entradas_se_anotan_una_vez_al_dia_y_vencen_sin_uso(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let cookie = sesion().await?;
    let dentro = async || {
        let response = app.get("/api/ui/session").with_session(&cookie).await;
        response.json()["logged_in"] == true
    };
    let used = async || -> laravel::Result<_> { Ok(PersonSession::query().first().await?.map(|s| s.last_used_at)) };
    let entered = used().await?;

    app.travel(23.hours());
    assert!(dentro().await);
    assert_eq!(used().await?, entered);
    app.travel(2.hours());
    assert!(dentro().await);
    assert_ne!(used().await?, entered);

    app.travel(32.days());
    assert!(!dentro().await);
    entrar(&app, USUARIO, CLAVE, IP).await.assert_ok();
    assert_eq!(entradas().await?, 1); // la vieja se limpió

    Ok(())
}

#[laravel::test]
async fn entrar_valida_sin_redirigir_ni_gastar_intentos(app: Application) {
    let revise = |campos: &str| json!({ "message": format!("Revise estos datos y vuelva a intentar: {campos}.") });
    let largo = "a".repeat(2001);
    for body in [
        json!({}),
        json!({ "user": 1, "password": ["x"] }),
        json!({ "user": &largo, "password": &largo }),
    ] {
        for _ in 0..2 {
            // Sin `Accept`: aun así JSON, nunca una redirección.
            app.post("/api/ui/login")
                .header("content-type", "application/json")
                .body(body.to_string())
                .await
                .assert_status(422)
                .assert_exact_json(revise("user, password"));
        }
    }
    app.post("/api/ui/login")
        .json(json!({ "user": USUARIO }))
        .await
        .assert_exact_json(revise("password"));
    // Los espacios solos no son una contraseña, ni gastan intentos.
    for _ in 0..6 {
        app.post("/api/ui/login")
            .json(json!({ "user": USUARIO, "password": "   " }))
            .await
            .assert_status(422)
            .assert_exact_json(revise("password"));
    }
    app.post("/api/ui/login")
        .json(json!({ "user": USUARIO, "password": CLAVE }))
        .await
        .assert_ok();
}

#[laravel::test]
async fn cinco_fallos_frenan_esa_ip_un_minuto(app: Application) {
    app.freeze_second();
    for _ in 0..6 {
        entrar(&app, USUARIO, CLAVE, IP).await.assert_ok(); // los aciertos no cuentan
    }
    for _ in 0..5 {
        entrar(&app, USUARIO, "mala", IP).await.assert_unauthorized();
    }
    app.travel(20.seconds());
    entrar(&app, USUARIO, CLAVE, IP)
        .await
        .assert_status(429)
        .assert_header("retry-after", "40")
        .assert_exact_json(json!({ "message": FRENADO }));
    entrar(&app, USUARIO, CLAVE, [198, 51, 100, 9]).await.assert_ok();
    app.travel(41.seconds());
    entrar(&app, USUARIO, CLAVE, IP).await.assert_ok();
}

fn sin_clave() -> Application {
    app::testing::configure().with_env("COORD_ADMIN_PASSWORD", "").create()
}

#[laravel::test(app = sin_clave)]
async fn sin_contrasena_configurada_nadie_entra(app: Application) -> laravel::Result<()> {
    for password in ["x", CLAVE] {
        entrar(&app, USUARIO, password, IP)
            .await
            .assert_status(401)
            .assert_exact_json(json!({ "message": MALA_ENTRADA }));
    }
    assert_eq!(entradas().await?, 0);
    app.get("/api/ui/logins/ZZZZ-9999")
        .with_session(sesion().await?)
        .await
        .assert_unauthorized();

    Ok(())
}

fn otra_clave() -> Application {
    app::testing::configure()
        .with_env("COORD_ADMIN_PASSWORD", "otra")
        .create()
}

#[laravel::test(app = otra_clave)]
async fn cambiar_la_contrasena_cierra_la_sesion(app: Application) -> laravel::Result<()> {
    // La huella que guarda la sesión de quien entró con `password`.
    let huella = |password: &str| -> String {
        let key = laravel::config().app.key.clone().unwrap_or_default();
        let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("una clave");
        mac.update(format!("{USUARIO}\n{password}").as_bytes());
        mac.finalize()
            .into_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    };
    let mut cookie = sesion().await?;
    assert_eq!(cookie["person"], huella("otra"));
    app.get("/api/ui/session")
        .with_session(&cookie)
        .await
        .assert_exact_json(json!({ "logged_in": true }));
    cookie["person"] = json!(huella(CLAVE));
    app.get("/api/ui/session")
        .with_session(&cookie)
        .await
        .assert_exact_json(json!({ "logged_in": false }));

    Ok(())
}

#[laravel::test]
async fn sin_csrf_no_se_entra_ni_se_sale_ni_se_aprueba(app: Application) -> laravel::Result<()> {
    let login = ask(&app, json!({})).await;
    let code = texto(&login["user_code"]);
    let cookie = sesion().await?;
    let pedidos = [
        (
            "/api/ui/login".to_owned(),
            json!({ "user": USUARIO, "password": CLAVE }),
        ),
        ("/api/ui/logout".to_owned(), json!({})),
        (format!("/api/ui/logins/{code}"), json!({ "approve": true })),
    ];
    for (path, body) in pedidos {
        app.post(path)
            .with_session(&cookie)
            .header("sec-fetch-site", "cross-site")
            .header("x-xsrf-token", "inventado")
            .json(body)
            .await
            .assert_status(419)
            .assert_exact_json(json!({ "message": CADUCADA }));
    }
    app.get("/api/ui/session")
        .with_session(&cookie)
        .await
        .assert_exact_json(json!({ "logged_in": true }));
    assert_eq!(entradas().await?, 1);
    poll(&app, &login["device_code"]).await.assert_status(202);

    Ok(())
}
