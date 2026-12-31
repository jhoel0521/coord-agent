//! Las reservas de RAM: los casos de `LeaseTest.php` y los de `SecurityTest.php` que las tocan.
use std::sync::{Arc, Mutex};

use app::coord::notifier::PushGateway;
use app::coord::{fecha, leases};
use app::models::*;
use app::testing::{agente, pc, puesto, sesion, who};
use laravel::db;
use laravel::model::{create, update};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};

/// La PC de `LeaseTest`, con lo que cada caso cambie.
fn muestra(cambios: Value) -> Value {
    let mut muestra = json!({ "os": "windows", "ram_total_mb": 16384, "ram_free_mb": 14000,
        "cpu_threads": 8, "cpu_pct": 10, "temp_c": 50 });
    for (clave, valor) in cambios.as_object().into_iter().flatten() {
        muestra[clave] = valor.clone();
    }

    muestra
}

/// La PC `PC-{token}` con su puesto `api`; el reloj queda detenido.
async fn equipo(app: &Application, token: &str) -> laravel::Result<Station> {
    app.freeze_second();
    let host = pc(token).await?;

    puesto(host.id, "api").await
}

async fn pedir_en(app: &Application, token: &str, ram: i64, cpu: i64, label: &str, host: Value) -> TestResponse {
    let body = json!({ "who": who("api"), "label": label, "ram_mb": ram, "cpu": cpu, "host": muestra(host) });

    agente(app, "leases", token, body).await
}

async fn pedir(app: &Application, ram: i64) -> TestResponse {
    pedir_en(app, "1", ram, 1, "pruebas", json!({})).await
}

fn id(respuesta: &TestResponse) -> i64 {
    respuesta.assert_created().json()["id"].as_i64().expect("el id")
}

async fn latir_en(app: &Application, token: &str, id: i64, used: i64, host: Value) -> TestResponse {
    agente(
        app,
        &format!("leases/{id}/beat"),
        token,
        json!({ "used_mb": used, "host": muestra(host) }),
    )
    .await
}

async fn latir(app: &Application, id: i64) -> TestResponse {
    latir_en(app, "1", id, 0, json!({})).await
}

async fn terminar_en(app: &Application, token: &str, id: i64, body: Value) -> TestResponse {
    agente(app, &format!("leases/{id}/end"), token, body).await
}

async fn terminar(app: &Application, id: i64, outcome: &str) -> TestResponse {
    terminar_en(app, "1", id, json!({ "outcome": outcome })).await
}

async fn reserva(id: i64) -> laravel::Result<Lease> {
    Lease::find_or_fail(id).await
}

async fn estado(id: i64) -> laravel::Result<String> {
    Ok(reserva(id).await?.status)
}

/// Cualquier pedido limpia, también uno de la persona.
async fn cualquier_pedido(app: &Application) {
    app.get("/api/ui/session").await.assert_ok();
}

#[laravel::test]
async fn con_lugar_empieza_y_actualiza_la_pc(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    let lease_id = id(pedir(&app, 4096)
        .await
        .assert_json(json!({ "status": "running", "reason": null, "position": null })));

    let lease = reserva(lease_id).await?;
    assert!(lease.heavy);
    assert!(lease.started_at.is_some());
    assert_eq!(lease.expires_at, fecha::ahora() + 90.seconds());
    let host = Host::query().first().await?.expect("la PC");
    assert_eq!((host.ram_free_mb, host.temp_c), (Some(14000), Some(50.0)));
    assert!(host.seen_at.is_some());

    latir_en(&app, "1", lease_id, 100, json!({ "temp_c": null, "ram_free_mb": 9000 }))
        .await
        .assert_ok()
        .assert_exact_json(
            json!({ "status": "running", "reason": null, "position": null, "kill": false, "waiting": 0 }),
        );
    let host = Host::query().first().await?.expect("la PC");
    assert_eq!((host.ram_free_mb, host.temp_c), (Some(9000), None));
    let lease = reserva(lease_id).await?;
    assert_eq!((lease.used_mb, lease.peak_mb), (Some(100), Some(100)));

    Ok(())
}

#[laravel::test]
async fn sin_ram_espera_y_dice_cuanta_falta(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    pedir_en(&app, "1", 6144, 1, "pruebas", json!({ "ram_free_mb": 5222 }))
        .await
        .assert_created()
        .assert_json(json!({
            "status": "queued", "position": 1, "reason": "Falta RAM: pide 6,0 GB y hay 2,1 GB para reservar",
        }));

    Ok(())
}

#[laravel::test]
async fn lo_imposible_se_rechaza_de_entrada(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    pedir(&app, 13313).await.assert_status(422).assert_exact_json(json!({
        "message": "Esta PC nunca podrá dar tanta RAM: pide 13,0 GB y como máximo hay 13,0 GB. Pida menos.",
    }));
    pedir_en(&app, "1", 100, 9, "x", json!({}))
        .await
        .assert_status(422)
        .assert_exact_json(json!({ "message": "Esta PC tiene 8 hilos de CPU y pide 9. Pida menos." }));
    assert_eq!(Lease::query().count().await?, 0);
    pedir_en(&app, "1", 13312, 8, "x", json!({ "ram_free_mb": 16384 }))
        .await
        .assert_created()
        .assert_json(json!({ "status": "running" }));

    Ok(())
}

#[laravel::test]
async fn los_datos_que_fallan_salen_en_el_orden_de_php(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    let falla = |campos: &str| json!({ "message": format!("Revise estos datos y vuelva a intentar: {campos}.") });

    agente(&app, "leases", "1", json!({}))
        .await
        .assert_status(422)
        .assert_exact_json(falla(
            "label, ram_mb, cpu, host, host.ram_total_mb, host.ram_free_mb, host.cpu_threads",
        ));
    // `who` se mira después de todo lo demás.
    agente(
        &app,
        "leases",
        "1",
        json!({ "label": "x", "ram_mb": "100", "cpu": 1, "host": muestra(json!({})) }),
    )
    .await
    .assert_status(422)
    .assert_exact_json(falla("who.root, who.section, who.session"));
    agente(
        &app,
        "leases/1/beat",
        "1",
        json!({ "used_mb": -1, "host": muestra(json!({ "cpu_threads": 0 })) }),
    )
    .await
    .assert_status(422)
    .assert_exact_json(falla("used_mb, host.cpu_threads"));
    agente(
        &app,
        "leases/1/end",
        "1",
        json!({ "outcome": "lost", "exit_code": 1.5, "peak_mb": -1 }),
    )
    .await
    .assert_status(422)
    .assert_exact_json(falla("outcome, exit_code, peak_mb"));

    // Como PHP: `true` vale 1 y un número con ceros delante no vale.
    let body = json!({ "who": who("api"), "label": "x", "ram_mb": true, "cpu": "05", "host": muestra(json!({})) });
    agente(&app, "leases", "1", body)
        .await
        .assert_status(422)
        .assert_exact_json(falla("cpu"));

    Ok(())
}

/// Los `coord` anteriores no mandan `command_key`: entre ellos sigue habiendo una sola pesada.
#[laravel::test]
async fn sin_command_key_una_pesada_por_pc_y_la_siguiente_empieza_al_terminar(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    equipo(&app, "2").await?;
    let primera = id(&pedir_en(&app, "1", 4096, 1, "e2e", json!({})).await);
    let segunda = id(pedir(&app, 4096)
        .await
        .assert_json(json!({ "status": "queued", "reason": "Hay otra prueba pesada en marcha: e2e" })));
    pedir_en(&app, "2", 4096, 1, "pruebas", json!({}))
        .await
        .assert_json(json!({ "status": "running" }));

    terminar_en(
        &app,
        "1",
        primera,
        json!({ "outcome": "finished", "exit_code": 7, "peak_mb": 3000 }),
    )
    .await
    .assert_ok()
    .assert_exact_json(json!({ "ok": true, "suggested_mb": null }));

    assert_eq!(estado(segunda).await?, "running");
    let lease = reserva(primera).await?;
    assert_eq!(
        (lease.status.as_str(), lease.exit_code, lease.peak_mb),
        ("finished", Some(7), Some(3000))
    );

    Ok(())
}

#[laravel::test]
async fn el_servidor_decide_que_es_pesada(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    for (ram, cpu, pesada) in [(3072, 1, true), (100, 4, true), (3071, 3, false)] {
        let body = json!({ "who": who("api"), "label": "x", "ram_mb": ram, "cpu": cpu, "heavy": false,
            "host": muestra(json!({})) });
        let lease_id = id(&agente(&app, "leases", "1", body).await);
        assert_eq!(reserva(lease_id).await?.heavy, pesada, "{ram} MB, {cpu} hilos");
    }

    Ok(())
}

#[laravel::test]
async fn la_chica_solo_se_adelanta_si_no_le_quita_nada_a_la_grande(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    pedir_en(&app, "1", 4096, 1, "e2e", json!({}))
        .await
        .assert_json(json!({ "status": "running" }));
    // Quedan 6832 para reservar y la pesada que espera aparta 5000.
    let grande = id(pedir(&app, 5000)
        .await
        .assert_json(json!({ "status": "queued", "position": 1 })));
    pedir(&app, 1000).await.assert_json(json!({ "status": "running" }));
    // Ahora quedan 5832: con 2000 le quitaría RAM a la grande.
    pedir(&app, 2000)
        .await
        .assert_json(json!({ "status": "queued", "position": 2 }));
    let lease = reserva(grande).await?;
    assert_eq!((lease.status.as_str(), lease.position), ("queued", Some(1)));

    Ok(())
}

#[laravel::test]
async fn nada_salta_a_la_que_espera_ram(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    let libre = json!({ "ram_free_mb": 9000 });
    let primera = id(pedir_en(&app, "1", 8000, 1, "x", libre.clone())
        .await
        .assert_json(json!({ "status": "queued" })));
    // Solas cabrían, pero usarían la RAM que pidió la primera, pesada o no.
    for (ram, lugar) in [(3072, 2), (500, 3)] {
        pedir_en(&app, "1", ram, 1, "x", libre.clone())
            .await
            .assert_json(json!({ "status": "queued", "position": lugar }));
    }

    latir_en(&app, "1", primera, 0, json!({ "ram_free_mb": 12000 }))
        .await
        .assert_json(json!({ "status": "running" }));

    Ok(())
}

#[laravel::test]
async fn la_cpu_y_la_temperatura_tambien_detienen_la_cola(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    pedir_en(&app, "1", 100, 1, "x", json!({ "temp_c": 88 }))
        .await
        .assert_json(json!({ "status": "queued", "reason": "La PC está caliente: 88 °C (límite 85 °C)" }));
    Lease::query().delete().await?;
    pedir_en(&app, "1", 4096, 1, "x", json!({ "cpu_pct": 93.4 }))
        .await
        .assert_json(json!({ "reason": "La CPU está al 93 %" }));
    Lease::query().delete().await?;
    for _ in 0..2 {
        pedir_en(&app, "1", 100, 3, "x", json!({}))
            .await
            .assert_json(json!({ "status": "running" }));
    }
    pedir_en(&app, "1", 100, 3, "x", json!({}))
        .await
        .assert_json(json!({ "status": "queued", "reason": "No quedan hilos de CPU sin reservar" }));

    Ok(())
}

#[laravel::test]
async fn el_silencio_libera_y_la_cola_avanza(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    let primera = id(&pedir(&app, 4096).await);
    let segunda = id(&pedir(&app, 4096).await);
    app.travel(40.seconds());
    latir(&app, segunda).await;
    app.travel(40.seconds());
    latir(&app, segunda).await.assert_json(json!({ "status": "queued" }));
    app.travel(11.seconds());

    cualquier_pedido(&app).await;
    assert_eq!(
        (estado(primera).await?, estado(segunda).await?),
        ("expired".into(), "running".into())
    );

    Ok(())
}

/// 45 s en cola y 90 en marcha: en el segundo justo todavía vive.
#[laravel::test]
async fn vence_un_segundo_despues_de_su_plazo(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    let corre = id(&pedir(&app, 4096).await);
    let espera = id(&pedir(&app, 4096).await);
    app.travel(45.seconds());
    leases::sweep().await?;
    assert_eq!(estado(espera).await?, "queued");
    app.travel(1.seconds());
    leases::sweep().await?;
    let lease = reserva(espera).await?;
    assert_eq!(
        (lease.status.as_str(), lease.reason.as_deref(), lease.position),
        ("lost", Some("Dejó de esperar"), None)
    );
    assert_eq!(lease.ended_at, Some(fecha::ahora()));

    app.travel(44.seconds());
    leases::sweep().await?;
    assert_eq!(estado(corre).await?, "running");
    app.travel(1.seconds());
    leases::sweep().await?;
    let lease = reserva(corre).await?;
    assert_eq!(
        (lease.status.as_str(), lease.reason.as_deref()),
        ("expired", Some("Dejó de dar señales"))
    );

    // Terminadas hace más de un día, se borran.
    app.travel(24.hours());
    leases::sweep().await?;
    assert_eq!(Lease::query().count().await?, 1);
    app.travel(91.seconds());
    leases::sweep().await?;
    assert_eq!(Lease::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn un_latido_tardio_la_revive_con_el_estado_que_tenia(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    let primera = id(&pedir(&app, 4096).await);
    let segunda = id(&pedir(&app, 4096).await);
    app.travel(46.seconds());
    cualquier_pedido(&app).await;
    assert_eq!(estado(segunda).await?, "lost");
    latir(&app, segunda)
        .await
        .assert_json(json!({ "status": "queued", "position": 1 }));

    app.travel(40.seconds());
    latir(&app, segunda).await;
    app.travel(10.seconds());
    cualquier_pedido(&app).await;
    assert_eq!(
        (estado(primera).await?, estado(segunda).await?),
        ("expired".into(), "running".into())
    );

    latir(&app, primera)
        .await
        .assert_json(json!({ "status": "running", "kill": false }));
    assert_eq!(estado(segunda).await?, "running");
    assert_eq!(reserva(primera).await?.ended_at, None);
    let tercera = id(pedir(&app, 4096).await.assert_json(json!({ "status": "queued" })));
    terminar(&app, primera, "finished").await;
    assert_eq!(estado(tercera).await?, "queued");
    terminar(&app, segunda, "finished").await;
    assert_eq!(estado(tercera).await?, "running");

    Ok(())
}

#[laravel::test]
async fn limpiar_no_escribe_si_nada_vencio(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    pedir(&app, 100).await.assert_created();
    let consultas = Arc::new(Mutex::new(Vec::new()));
    let anota = consultas.clone();
    db::listen(move |consulta| anota.lock().expect("el candado").push(consulta.sql.to_lowercase()));

    leases::sweep().await?;

    let consultas = consultas.lock().expect("el candado");
    assert!(!consultas.is_empty());
    assert!(consultas.iter().all(|sql| sql.starts_with("select")), "{consultas:?}");

    Ok(())
}

#[laravel::test]
async fn la_persona_libera_una_reserva(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    let primera = id(&pedir(&app, 4096).await);
    let segunda = id(&pedir(&app, 4096).await);
    let cookie = sesion().await?;

    app.delete(format!("/api/ui/leases/{primera}"))
        .with_session(&cookie)
        .await
        .assert_ok();

    assert_eq!(estado(segunda).await?, "running");
    assert_eq!(
        reserva(primera).await?.reason.as_deref(),
        Some("La persona la liberó desde el tablero")
    );
    latir(&app, primera)
        .await
        .assert_ok()
        .assert_json(json!({ "status": "cancelled", "kill": false }));
    terminar(&app, primera, "finished").await.assert_ok();
    assert_eq!(estado(primera).await?, "cancelled");

    // Una vencida que la persona libera ya no revive.
    app.travel(91.seconds());
    cualquier_pedido(&app).await;
    let cookie = sesion().await?;
    app.delete(format!("/api/ui/leases/{segunda}"))
        .with_session(&cookie)
        .await
        .assert_ok();
    latir(&app, segunda).await.assert_json(json!({ "status": "cancelled" }));
    app.delete("/api/ui/leases/999")
        .with_session(&cookie)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn quitar_el_puesto_mueve_la_cola(app: Application) -> laravel::Result<()> {
    let station = equipo(&app, "1").await?;
    let primera = id(&pedir(&app, 4096).await);
    let web = puesto(station.host_id, "web").await?;
    let body = json!({ "who": who("web"), "label": "x", "ram_mb": 4096, "cpu": 1, "host": muestra(json!({})) });
    let segunda = id(&agente(&app, "leases", "1", body).await);

    leases::release_station(&station).await?;

    assert_eq!(
        (estado(primera).await?, estado(segunda).await?),
        ("cancelled".into(), "running".into())
    );
    assert_eq!(
        reserva(primera).await?.reason.as_deref(),
        Some("La persona quitó el puesto")
    );
    assert_eq!(reserva(segunda).await?.station_id, web.id);

    Ok(())
}

async fn cortada(id: i64) -> laravel::Result<bool> {
    Ok(reserva(id).await?.kill_at.is_some())
}

#[laravel::test]
async fn sin_ram_se_corta_solo_la_que_mas_se_paso(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    let glotona = id(&pedir(&app, 2000).await);
    let quieta = id(&pedir(&app, 2000).await);
    let grande = id(&pedir(&app, 3000).await);
    let poca = json!({ "ram_free_mb": 1023 });
    let no = json!({ "kill": false });
    latir_en(&app, "1", glotona, 6000, json!({})).await;
    latir_en(&app, "1", grande, 3200, json!({})).await;

    // Una lectura sola no corta, y una buena vuelve la cuenta a cero.
    latir_en(&app, "1", quieta, 1000, poca.clone()).await.assert_json(&no);
    latir_en(&app, "1", quieta, 1000, json!({ "ram_free_mb": 1024 }))
        .await
        .assert_json(&no);
    latir_en(&app, "1", quieta, 1000, poca.clone()).await.assert_json(&no);
    assert!(!cortada(glotona).await?);

    latir_en(&app, "1", quieta, 1000, poca.clone()).await.assert_json(&no);
    assert!(cortada(glotona).await?);
    latir_en(&app, "1", grande, 9000, poca.clone()).await.assert_json(&no);
    latir_en(&app, "1", grande, 9000, poca.clone()).await.assert_json(&no); // no se elige otra
    // Con la RAM recuperada no se corta, ni siquiera a la elegida.
    latir_en(&app, "1", glotona, 6000, json!({ "ram_free_mb": 5000 }))
        .await
        .assert_json(&no);
    latir_en(&app, "1", glotona, 6000, poca.clone())
        .await
        .assert_json(json!({ "status": "running", "kill": true }));

    // Si no termina en 15 s, se puede elegir de nuevo.
    app.travel(16.seconds());
    latir_en(&app, "1", grande, 9000, poca)
        .await
        .assert_json(json!({ "kill": true }));

    Ok(())
}

#[laravel::test]
async fn sin_exceso_se_corta_la_que_mas_usa(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    let chica = id(&pedir(&app, 2000).await);
    let larga = id(&pedir(&app, 5000).await);
    let poca = json!({ "ram_free_mb": 500 });
    latir_en(&app, "1", larga, 4000, json!({})).await;

    for _ in 0..2 {
        latir_en(&app, "1", chica, 1500, poca.clone())
            .await
            .assert_json(json!({ "kill": false }));
    }
    latir_en(&app, "1", larga, 4000, poca.clone())
        .await
        .assert_json(json!({ "kill": true }));

    // Al terminar la cortada, las demás cuentan de nuevo desde cero.
    terminar(&app, larga, "killed").await.assert_ok();
    latir_en(&app, "1", chica, 1500, poca.clone())
        .await
        .assert_json(json!({ "kill": false }));
    latir_en(&app, "1", chica, 1500, poca)
        .await
        .assert_json(json!({ "kill": true }));

    Ok(())
}

#[laravel::test]
async fn una_cortada_deja_una_tarjeta_importante_y_un_aviso(app: Application) -> laravel::Result<()> {
    let enviados = Arc::new(Mutex::new(Vec::<Value>::new()));
    let anota = enviados.clone();
    app.swap(PushGateway::fake(move |_, json, _| {
        anota
            .lock()
            .expect("el candado")
            .push(serde_json::from_str(json).expect("el aviso"));
        Ok(201)
    }));
    app.travel_to("2026-12-23T12:00:00Z".parse::<Timestamp>().expect("fecha"));
    let station = equipo(&app, "1").await?;
    create!(PushSubscription {
        endpoint: "https://tablero.example/push/1",
        p256dh: "p",
        auth: "a"
    })
    .await?;
    let lease_id = id(&pedir_en(&app, "1", 4096, 1, "e2e", json!({})).await);
    latir_en(&app, "1", lease_id, 12288, json!({})).await;

    terminar_en(&app, "1", lease_id, json!({ "outcome": "killed", "peak_mb": 12000 }))
        .await
        .assert_ok();
    terminar(&app, lease_id, "killed")
        .await
        .assert_ok()
        .assert_exact_json(json!({ "ok": true, "suggested_mb": null }));
    terminar_en(&app, "1", lease_id, json!({ "outcome": "finished", "exit_code": 0 }))
        .await
        .assert_ok();

    let lease = reserva(lease_id).await?;
    assert_eq!(
        (lease.status.as_str(), lease.exit_code, lease.peak_mb),
        ("killed", None, Some(12288))
    );
    let cards: Vec<Card> = Card::all().await?.into_iter().collect();
    assert_eq!(cards.len(), 1);
    let card = &cards[0];
    assert_eq!(
        (card.key.clone(), card.col.as_str(), card.important, card.station_id),
        (format!("kill-{lease_id}"), "done", true, station.id),
    );
    let resumen = card.summary.as_deref().unwrap_or_default();
    assert!(
        resumen.contains("«e2e» había reservado 4,0 GB y llegó a usar 12,0 GB"),
        "{resumen}"
    );
    app::testing::esperar_avisos(&app).await;
    let enviados = enviados.lock().expect("el candado");
    assert_eq!(enviados.len(), 1);
    assert_eq!(enviados[0]["title"], "Prueba cortada · demo-app");
    assert_eq!(enviados[0]["url"], "/?tab=tablero");

    Ok(())
}

#[laravel::test]
async fn otra_pc_no_puede_latir_ni_terminar(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    equipo(&app, "2").await?;
    let lease_id = id(&pedir(&app, 4096).await);

    latir_en(&app, "2", lease_id, 0, json!({})).await.assert_not_found();
    terminar_en(&app, "2", lease_id, json!({ "outcome": "killed" }))
        .await
        .assert_not_found();

    assert_eq!(estado(lease_id).await?, "running");
    assert_eq!(Card::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn otra_sesion_no_pide_pero_los_latidos_cuentan(app: Application) -> laravel::Result<()> {
    let mut station = equipo(&app, "1").await?;
    let lease_id = id(&pedir(&app, 4096).await);
    update!(station { session: "s2" }).await?;

    pedir(&app, 100).await.assert_status(409);
    latir_en(&app, "1", lease_id, 200, json!({}))
        .await
        .assert_ok()
        .assert_json(json!({ "status": "running" }));
    terminar(&app, lease_id, "finished").await.assert_ok();

    Ok(())
}

/// Una fila de `SecurityTest`, creada por fuera de la API.
async fn fila(station: &Station, status: &str) -> laravel::Result<()> {
    let now = fecha::ahora();
    create!(Lease {
        host_id: station.host_id,
        station_id: station.id,
        label: "x",
        ram_mb: 100,
        cpu: 1,
        status: status,
        ttl_seconds: 90,
        expires_at: now + 1.hour(),
        ended_at: (status == "finished").then_some(now),
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn datos_imposibles_de_la_pc_no_reservan(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    for malo in [
        json!({ "temp_c": "1e999" }),
        json!({ "temp_c": -51 }),
        json!({ "cpu_pct": 101 }),
        json!({ "cpu_pct": "1e999" }),
        json!({ "ram_free_mb": "1e999" }),
    ] {
        pedir_en(&app, "1", 100, 1, "x", malo).await.assert_status(422);
    }
    assert_eq!(Lease::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn el_largo_de_sub(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    for (largo, estado) in [(121, 422), (120, 201)] {
        let body = json!({ "who": who("api"), "sub": "ñ".repeat(largo), "label": "x", "ram_mb": 100, "cpu": 1,
            "host": muestra(json!({})) });
        agente(&app, "leases", "1", body).await.assert_status(estado);
    }

    Ok(())
}

#[laravel::test]
async fn las_pruebas_cortadas_tampoco_se_acumulan(app: Application) -> laravel::Result<()> {
    let station = equipo(&app, "1").await?;
    for i in 1..=100 {
        create!(Card {
            station_id: station.id,
            key: format!("vieja-{i}"),
            col: "done",
            title: "x",
            important: true,
            dropped: true,
        })
        .await?;
    }
    let lease_id = id(&pedir(&app, 100).await);
    terminar(&app, lease_id, "killed").await.assert_ok();

    assert_eq!(Card::query().count().await?, 100);
    assert!(
        Card::query()
            .filter(Card::key.eq(format!("kill-{lease_id}")))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn tampoco_las_reservas(app: Application) -> laravel::Result<()> {
    let station = equipo(&app, "1").await?;
    for _ in 0..130 {
        fila(&station, "finished").await?;
    }
    for _ in 0..99 {
        fila(&station, "queued").await?;
    }
    pedir(&app, 100).await.assert_created();
    pedir(&app, 100).await.assert_status(422).assert_exact_json(json!({
        "message": "Esta PC ya tiene 100 pruebas en marcha o en cola. Espere a que terminen.",
    }));

    let tablero = app.get("/api/ui/board").with_session(&sesion().await?).await;
    let json = tablero.assert_ok().json();
    let todas = json["leases"].as_array().expect("las reservas");
    assert_eq!(todas.len(), 200);
    let menor = todas
        .iter()
        .filter(|l| l["status"] == "finished")
        .filter_map(|l| l["id"].as_i64())
        .min();
    assert_eq!(menor, Some(31));

    Ok(())
}

#[test]
fn gb_redondea_como_php() {
    for (mb, texto) in [
        (0, "0,0"),
        (256, "0,3"),
        (1280, "1,3"),
        (2150, "2,1"),
        (6144, "6,0"),
        (13313, "13,0"),
    ] {
        assert_eq!(leases::gb(mb), texto);
    }
}

/// Una copia de la base que hizo el PHP real.
fn sobre_php() -> Application {
    let copia = format!("storage/app/reservas-php-{}.sqlite", std::process::id());
    let raiz = env!("CARGO_MANIFEST_DIR");
    std::fs::copy(format!("{raiz}/tests/fixtures/php.sqlite"), format!("{raiz}/{copia}")).expect("copiar la base");

    app::testing::sin_migrar().with_env("DB_DATABASE", copia).create()
}

#[laravel::test(app = sobre_php)]
async fn las_fechas_de_php_y_las_nuevas_vencen_igual(app: Application) -> laravel::Result<()> {
    app.command("migrate --force").await.assert_successful();
    app.travel_to("2026-12-23T12:00:00.5Z".parse::<Timestamp>().expect("fecha"));
    let station = Station::query().first().await?.expect("el puesto");
    for (label, vence, termino) in [
        ("rust-vencida", "2026-12-23 11:59:59", None),
        ("rust-justa", "2026-12-23 12:00:00", None),
        ("rust-vieja", "2026-12-23 12:00:00", Some("2026-12-22 11:59:59")),
        ("rust-reciente", "2026-12-23 12:00:00", Some("2026-12-22 12:00:01")),
    ] {
        create!(Lease {
            host_id: station.host_id,
            station_id: station.id,
            label,
            ram_mb: 1,
            status: if termino.is_some() { "finished" } else { "running" },
            ttl_seconds: 90,
            expires_at: fecha::leer(vence).expect("fecha"),
            ended_at: termino.and_then(fecha::leer),
        })
        .await?;
    }

    leases::sweep().await?;

    let de = |status: &'static str| {
        Lease::query()
            .filter(Lease::status.eq(status))
            .order_by(Lease::id)
            .pluck(Lease::label)
    };
    assert_eq!(de("expired").await?, ["ayer", "vencida", "rust-vencida"]);
    assert_eq!(de("running").await?, ["justa", "vigente", "rust-justa"]);
    assert_eq!(de("finished").await?, ["rust-reciente"]);

    Ok(())
}

fn en(archivo: &str) -> Application {
    app::testing::sin_migrar()
        .with_env("DB_DATABASE", archivo.to_owned())
        .create()
}

fn archivo_de_carrera() -> String {
    format!("storage/app/carrera-{}.sqlite", std::process::id())
}

fn archivo_de_cupo() -> String {
    format!("storage/app/cupo-{}.sqlite", std::process::id())
}

fn en_archivo() -> Application {
    limpio(archivo_de_carrera())
}

fn en_otro_archivo() -> Application {
    limpio(archivo_de_cupo())
}

fn limpio(archivo: String) -> Application {
    for resto in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}/{archivo}{resto}", env!("CARGO_MANIFEST_DIR")));
    }

    en(&archivo)
}

/// Veinte pedidos a la vez sobre un archivo, repartidos entre dos aplicaciones como entre dos
/// procesos: sin `command_key` queda una sola pesada en marcha y nadie recibe un error.
#[laravel::test(app = en_archivo)]
async fn veinte_a_la_vez_sin_command_key_dejan_una_sola_en_marcha(app: Application) -> laravel::Result<()> {
    app.command("migrate --force").await.assert_successful();
    equipo(&app, "1").await?;
    let otra = en(&archivo_de_carrera());
    otra.freeze_second();

    for ronda in 1..=5 {
        let mut pedidos = tokio::task::JoinSet::new();
        for i in 0..20 {
            let quien = if i % 2 == 0 { &app } else { &otra };
            let body =
                json!({ "who": who("api"), "label": "e2e", "ram_mb": 4096, "cpu": 1, "host": muestra(json!({})) });
            pedidos.spawn(agente(quien, "leases", "1", body).into_future());
        }

        let mut lugares = Vec::new();
        let mut en_marcha = 0;
        for respuesta in pedidos.join_all().await {
            let json = respuesta.assert_created().json();
            match json["position"].as_i64() {
                Some(lugar) => lugares.push(lugar),
                None => en_marcha += 1,
            }
        }
        lugares.sort_unstable();
        assert_eq!(en_marcha, 1, "ronda {ronda}");
        assert_eq!(lugares, (1..=19).collect::<Vec<i64>>(), "ronda {ronda}");
        assert_eq!(
            Lease::query().filter(Lease::status.eq("running")).count().await?,
            1,
            "ronda {ronda}"
        );
        Lease::query().delete().await?;
    }

    Ok(())
}

/// Un puesto `proyecto` en la PC de `equipo`; la sección se llama igual.
async fn proyecto(host_id: i64, nombre: &str) -> laravel::Result<()> {
    create!(Station {
        host_id,
        root: "/demo-app",
        section: nombre,
        project: nombre,
        goal: "MVP",
        tool: "claude-code",
        session: "s1",
    })
    .await?;

    Ok(())
}

/// Una prueba pesada del puesto `seccion`.
async fn pide(app: &Application, token: &str, seccion: &str) -> i64 {
    let body = json!({ "who": who(seccion), "label": seccion, "ram_mb": 4096, "cpu": 1, "host": muestra(json!({})) });

    id(&agente(app, "leases", token, body).await)
}

/// Una PC con una prueba en marcha y los puestos `uno`, `dos` y `tres`.
async fn ocupada(app: &Application, token: &str) -> laravel::Result<i64> {
    let station = equipo(app, token).await?;
    for nombre in ["uno", "dos", "tres"] {
        proyecto(station.host_id, nombre).await?;
    }

    Ok(pide(app, token, "api").await)
}

async fn lugar(id: i64) -> laravel::Result<Option<i64>> {
    Ok(reserva(id).await?.position)
}

async fn ordenar(app: &Application, proyectos: Value) -> laravel::Result<()> {
    app.put("/api/ui/project-order")
        .with_session(sesion().await?)
        .json(json!({ "projects": proyectos }))
        .await
        .assert_ok();

    Ok(())
}

/// Atrasa la llegada: esperar de verdad vencería la reserva mucho antes.
async fn espera_desde(id: i64, segundos: i64) -> laravel::Result<()> {
    let mut lease = reserva(id).await?;
    update!(lease {
        queued_at: Some(fecha::ahora() - segundos.seconds())
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn el_proyecto_de_la_lista_es_el_siguiente(app: Application) -> laravel::Result<()> {
    let corre = ocupada(&app, "1").await?;
    // Un nombre que ya no existe se ignora.
    ordenar(&app, json!(["borrado", "tres", "dos"])).await?;
    let uno = pide(&app, "1", "uno").await;
    let dos = pide(&app, "1", "dos").await;
    let tres = pide(&app, "1", "tres").await;
    let otra_dos = pide(&app, "1", "dos").await;
    assert_eq!(
        (
            lugar(tres).await?,
            lugar(dos).await?,
            lugar(otra_dos).await?,
            lugar(uno).await?
        ),
        (Some(1), Some(2), Some(3), Some(4))
    );

    terminar(&app, corre, "finished").await.assert_ok();
    assert_eq!(estado(tres).await?, "running");
    for otra in [uno, dos, otra_dos] {
        assert_eq!(estado(otra).await?, "queued");
    }

    Ok(())
}

#[laravel::test]
async fn sin_lista_va_por_llegada(app: Application) -> laravel::Result<()> {
    let corre = ocupada(&app, "1").await?;
    let uno = pide(&app, "1", "uno").await;
    let dos = pide(&app, "1", "dos").await;
    let tres = pide(&app, "1", "tres").await;
    assert_eq!(
        (lugar(uno).await?, lugar(dos).await?, lugar(tres).await?),
        (Some(1), Some(2), Some(3))
    );

    terminar(&app, corre, "finished").await.assert_ok();
    assert_eq!(estado(uno).await?, "running");

    Ok(())
}

#[laravel::test]
async fn a_los_60_minutos_pasa_delante_de_la_lista(app: Application) -> laravel::Result<()> {
    let corre = ocupada(&app, "1").await?;
    ordenar(&app, json!(["tres"])).await?;
    let uno = pide(&app, "1", "uno").await;
    let dos = pide(&app, "1", "dos").await;
    let tres = pide(&app, "1", "tres").await;

    espera_desde(dos, 3599).await?;
    latir(&app, dos).await.assert_json(json!({ "position": 3 }));
    assert_eq!(lugar(tres).await?, Some(1));

    // Entre las que ya esperaron de más vale la llegada, no quién espera hace más.
    espera_desde(dos, 7200).await?;
    espera_desde(uno, 3600).await?;
    latir(&app, dos).await.assert_json(json!({ "position": 2 }));
    assert_eq!((lugar(uno).await?, lugar(tres).await?), (Some(1), Some(3)));

    terminar(&app, corre, "finished").await.assert_ok();
    assert_eq!(estado(uno).await?, "running");

    Ok(())
}

#[laravel::test]
async fn al_cambiar_el_orden_se_reparte_de_nuevo_en_todas_las_pcs(app: Application) -> laravel::Result<()> {
    let mut esperan = Vec::new();
    for token in ["1", "2"] {
        ocupada(&app, token).await?;
        esperan.push((pide(&app, token, "uno").await, pide(&app, token, "dos").await));
    }

    ordenar(&app, json!(["dos"])).await?;

    let tablero = app
        .get("/api/ui/board")
        .with_session(sesion().await?)
        .await
        .assert_ok()
        .json();
    let en_tablero = |id: i64| {
        let filas = tablero["leases"].as_array().expect("las reservas");
        filas.iter().find(|x| x["id"] == id).expect("la reserva")["position"].clone()
    };
    for (uno, dos) in esperan {
        assert_eq!((lugar(dos).await?, lugar(uno).await?), (Some(1), Some(2)));
        assert_eq!((en_tablero(dos), en_tablero(uno)), (json!(1), json!(2)));
    }

    Ok(())
}

#[laravel::test]
async fn el_latido_dice_cuantas_esperan_en_su_pc(app: Application) -> laravel::Result<()> {
    let corre = ocupada(&app, "1").await?;
    ocupada(&app, "2").await?;
    pide(&app, "2", "uno").await;
    latir(&app, corre).await.assert_json(json!({ "waiting": 0 }));
    let uno = pide(&app, "1", "uno").await;
    pide(&app, "1", "dos").await;
    latir(&app, corre).await.assert_json(json!({ "waiting": 2 }));
    latir(&app, uno).await.assert_json(json!({ "waiting": 2 }));

    Ok(())
}

#[laravel::test]
async fn repartir_no_consulta_una_vez_por_cada_una_que_espera(app: Application) -> laravel::Result<()> {
    ocupada(&app, "1").await?;
    ordenar(&app, json!(["dos"])).await?;
    pide(&app, "1", "uno").await;
    pide(&app, "1", "dos").await;
    let host = Host::query().first().await?.expect("la PC");
    let consultas = Arc::new(Mutex::new(0));
    let anota = consultas.clone();
    db::listen(move |consulta| {
        if consulta.sql.to_lowercase().starts_with("select") {
            *anota.lock().expect("el candado") += 1;
        }
    });
    let medir = async || -> laravel::Result<u32> {
        let antes = *consultas.lock().expect("el candado");
        leases::advance(&host).await?;
        Ok(*consultas.lock().expect("el candado") - antes)
    };

    let con_dos = medir().await?;
    pide(&app, "1", "tres").await;
    pide(&app, "1", "uno").await;
    assert_eq!(medir().await?, con_dos);

    Ok(())
}

#[laravel::test]
async fn al_ordenar_las_consultas_no_crecen_con_las_pcs(app: Application) -> laravel::Result<()> {
    let consultas = Arc::new(Mutex::new(0));
    let anota = consultas.clone();
    db::listen(move |consulta| {
        if consulta.sql.to_lowercase().starts_with("select") {
            *anota.lock().expect("el candado") += 1;
        }
    });
    let medir = async || -> laravel::Result<u32> {
        let entrada = sesion().await?;
        let antes = *consultas.lock().expect("el candado");
        app.put("/api/ui/project-order")
            .with_session(entrada)
            .json(json!({ "projects": ["dos"] }))
            .await
            .assert_ok();
        Ok(*consultas.lock().expect("el candado") - antes)
    };
    let llenar = async |token: &str| -> laravel::Result<()> {
        ocupada(&app, token).await?;
        pide(&app, token, "uno").await;
        pide(&app, token, "dos").await;
        Ok(())
    };

    llenar("1").await?;
    let con_una = medir().await?;
    llenar("2").await?;
    llenar("3").await?;
    assert_eq!(medir().await?, con_una);

    Ok(())
}

/// La huella de un comando de mentira.
fn clave(numero: i64) -> String {
    format!("{numero:064x}")
}

/// Un pedido de `coord` nuevo, con la huella del comando.
fn nueva(seccion: &str, ram: i64, cpu: i64, numero: i64, host: Value) -> Value {
    json!({ "who": who(seccion), "label": seccion, "ram_mb": ram, "cpu": cpu, "command_key": clave(numero),
        "host": muestra(host) })
}

async fn pedir_nueva(app: &Application, body: Value) -> TestResponse {
    agente(app, "leases", "1", body).await
}

#[laravel::test]
async fn corren_a_la_vez_todas_las_que_caben(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    // 23 GB libres menos el margen de 3: quedan 20 para reservar.
    let libre = json!({ "ram_total_mb": 65536, "ram_free_mb": 23552 });
    let mut ids = Vec::new();
    for numero in 0..7 {
        ids.push(id(
            &pedir_nueva(&app, nueva("api", 3072, 1, numero, libre.clone())).await
        ));
    }
    let en_marcha = async || Lease::query().filter(Lease::status.eq("running")).count().await;
    let late = async || {
        for id in &ids {
            latir_en(&app, "1", *id, 0, libre.clone()).await.assert_ok();
        }
    };
    assert_eq!(en_marcha().await?, 1);
    assert_eq!(
        reserva(ids[1]).await?.reason.as_deref(),
        Some("Dejando arrancar a otra prueba grande")
    );

    app.travel(9.seconds());
    late().await;
    assert_eq!(en_marcha().await?, 1);
    app.travel(1.seconds());
    late().await;
    assert_eq!(en_marcha().await?, 2);
    for esperadas in [3, 4, 5, 6, 6] {
        app.travel(10.seconds());
        late().await;
        assert_eq!(en_marcha().await?, esperadas);
    }
    assert_eq!(
        reserva(ids[6]).await?.reason.as_deref(),
        Some("Falta RAM: pide 3,0 GB y hay 2,0 GB para reservar")
    );

    Ok(())
}

#[laravel::test]
async fn con_la_cpu_al_95_entra_una_chica_y_no_una_pesada(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    let llena = json!({ "cpu_pct": 95 });
    pedir_nueva(&app, nueva("api", 4096, 1, 1, llena.clone()))
        .await
        .assert_json(json!({ "status": "queued", "reason": "La CPU está al 95 %" }));
    pedir_nueva(&app, nueva("api", 500, 1, 2, llena))
        .await
        .assert_json(json!({ "status": "running" }));

    Ok(())
}

#[laravel::test]
async fn una_anterior_y_una_nueva_pesadas_corren_a_la_vez(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    pedir(&app, 4096).await.assert_json(json!({ "status": "running" }));
    let otra = id(&pedir_nueva(&app, nueva("api", 4096, 1, 1, json!({}))).await);
    app.travel(10.seconds());
    latir(&app, otra).await.assert_json(json!({ "status": "running" }));
    // Dos anteriores, no, aunque pasen los 10 segundos.
    Lease::query().filter(Lease::id.eq(otra)).delete().await?;
    let vieja = id(&pedir(&app, 4096).await);
    app.travel(10.seconds());
    latir(&app, vieja)
        .await
        .assert_json(json!({ "status": "queued", "reason": "Hay otra prueba pesada en marcha: pruebas" }));

    Ok(())
}

/// 14000 MB libres menos el margen dejan 10928: caben cinco de 2 GB, nunca seis.
#[laravel::test(app = en_otro_archivo)]
async fn veinte_a_la_vez_dejan_en_marcha_las_que_caben(app: Application) -> laravel::Result<()> {
    app.command("migrate --force").await.assert_successful();
    equipo(&app, "1").await?;
    let otra = en(&archivo_de_cupo());
    otra.freeze_second();

    for ronda in 1..=20 {
        let mut pedidos = tokio::task::JoinSet::new();
        for i in 0..20 {
            let quien = if i % 2 == 0 { &app } else { &otra };
            pedidos.spawn(agente(quien, "leases", "1", nueva("api", 2048, 1, i, json!({}))).into_future());
        }
        let mut lugares = Vec::new();
        for respuesta in pedidos.join_all().await {
            lugares.extend(respuesta.assert_created().json()["position"].as_i64());
        }
        lugares.sort_unstable();
        assert_eq!(lugares, (1..=15).collect::<Vec<i64>>(), "ronda {ronda}");
        assert_eq!(
            Lease::query().filter(Lease::status.eq("running")).count().await?,
            5,
            "ronda {ronda}"
        );
        Lease::query().delete().await?;
    }

    Ok(())
}

#[laravel::test]
async fn la_huella_y_el_adelanto_se_validan(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    for (campo, malo) in [
        ("command_key", json!("a".repeat(63))),
        ("command_key", json!("g".repeat(64))),
        ("command_key", json!(7)),
        ("next", json!("quizás")),
        ("next", json!(2)),
    ] {
        let mut body = nueva("api", 100, 1, 1, json!({}));
        body[campo] = malo;
        pedir_nueva(&app, body)
            .await
            .assert_status(422)
            .assert_exact_json(json!({ "message": format!("Revise estos datos y vuelva a intentar: {campo}.") }));
    }
    assert_eq!(Lease::query().count().await?, 0);

    Ok(())
}

/// Corre una prueba con esa huella, que tarda `segundos`, y devuelve la sugerencia.
async fn corrida(app: &Application, numero: i64, pico: Option<i64>, segundos: i64, fin: Value) -> Value {
    let lease_id = id(pedir_nueva(app, nueva("api", 1000, 1, numero, json!({})))
        .await
        .assert_json(json!({ "status": "running" })));
    app.travel(segundos.seconds());
    let mut body = fin;
    body["peak_mb"] = json!(pico);

    terminar_en(app, "1", lease_id, body).await.assert_ok().json()["suggested_mb"].clone()
}

fn bien() -> Value {
    json!({ "outcome": "finished", "exit_code": 0 })
}

async fn historia() -> laravel::Result<Vec<i64>> {
    db::table("test_stats").order_by("id").pluck::<i64>("peak_mb").await
}

#[laravel::test]
async fn solo_guarda_las_que_terminan_bien_y_con_medida(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    for (pico, fin) in [
        (Some(4000), json!({ "outcome": "finished", "exit_code": 1 })),
        (Some(4000), json!({ "outcome": "finished" })),
        (Some(4000), json!({ "outcome": "killed", "exit_code": 0 })),
        (Some(4000), json!({ "outcome": "cancelled", "exit_code": 0 })),
        (None, bien()),
        (Some(0), bien()),
    ] {
        assert_eq!(corrida(&app, 1, pico, 2, fin).await, Value::Null);
    }
    // Una versión anterior no manda la huella.
    let vieja = id(&pedir(&app, 100).await);
    terminar_en(
        &app,
        "1",
        vieja,
        json!({ "outcome": "finished", "exit_code": 0, "peak_mb": 500 }),
    )
    .await
    .assert_exact_json(json!({ "ok": true, "suggested_mb": null }));
    assert_eq!(historia().await?, Vec::<i64>::new());

    // 2 GB más 50 % son 3.
    assert_eq!(corrida(&app, 1, Some(2048), 60, bien()).await, 3072);
    assert_eq!(historia().await?, [2048]);
    let segundos = db::table("test_stats").pluck::<i64>("seconds").await?;
    assert_eq!(segundos, [60]);
    // Una que falla no la cambia; manda el mayor pico y se redondea a medio giga hacia arriba.
    let falla = json!({ "outcome": "finished", "exit_code": 1 });
    assert_eq!(corrida(&app, 1, Some(9000), 2, falla).await, 3072);
    assert_eq!(corrida(&app, 1, Some(1000), 60, bien()).await, 3072);
    assert_eq!(corrida(&app, 1, Some(2049), 60, bien()).await, 3584);
    // Otro comando no la hereda.
    assert_eq!(corrida(&app, 2, Some(100), 60, bien()).await, 512);

    Ok(())
}

#[laravel::test]
async fn la_sugerencia_no_pasa_lo_que_la_pc_puede_dar(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    // 9 GB usados en una PC de 16 con 3 de margen.
    assert_eq!(corrida(&app, 1, Some(9216), 60, bien()).await, 13312);

    // Repetir el final no guarda otra corrida y contesta lo mismo.
    let ultima = Lease::query()
        .order_by(Lease::id.desc())
        .first()
        .await?
        .expect("la reserva");
    terminar_en(&app, "1", ultima.id, bien())
        .await
        .assert_exact_json(json!({ "ok": true, "suggested_mb": 13312 }));
    assert_eq!(historia().await?, [9216]);

    Ok(())
}

#[laravel::test]
async fn quedan_las_10_ultimas_y_se_borran_a_los_30_dias(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    corrida(&app, 2, Some(700), 1, bien()).await;
    for pico in 1..=12 {
        corrida(&app, 1, Some(pico), 1, bien()).await;
    }
    assert_eq!(historia().await?, [vec![700], (3..=12).collect()].concat());

    app.travel(29.days());
    corrida(&app, 1, Some(50), 1, bien()).await;
    Lease::query().delete().await?;
    leases::sweep().await?;
    assert_eq!(historia().await?.len(), 11);
    // Sin ninguna reserva, lo único viejo es la historia.
    app.travel(25.hours());
    cualquier_pedido(&app).await;
    assert_eq!(historia().await?, [50]);

    Ok(())
}

/// El agente adelanta una prueba del puesto `seccion`.
async fn adelantar(app: &Application, id: i64, seccion: &str) -> TestResponse {
    agente(app, &format!("leases/{id}/next"), "1", json!({ "who": who(seccion) })).await
}

async fn adelanta_persona(app: &Application, id: i64) -> laravel::Result<TestResponse> {
    Ok(app
        .post(format!("/api/ui/leases/{id}/next"))
        .with_session(sesion().await?)
        .await)
}

async fn devolver(app: &Application, id: i64) -> laravel::Result<TestResponse> {
    Ok(app
        .delete(format!("/api/ui/leases/{id}/next"))
        .with_session(sesion().await?)
        .await)
}

async fn quien_adelanto(id: i64) -> laravel::Result<Option<String>> {
    Ok(reserva(id).await?.advanced_by)
}

#[laravel::test]
async fn la_adelantada_es_la_siguiente(app: Application) -> laravel::Result<()> {
    let corre = ocupada(&app, "1").await?;
    ordenar(&app, json!(["uno"])).await?;
    let uno = pide(&app, "1", "uno").await;
    let dos = pide(&app, "1", "dos").await;
    let tres = pide(&app, "1", "tres").await;
    let otra_tres = pide(&app, "1", "tres").await;
    // También pasa delante de quien lleva más de 60 minutos.
    espera_desde(dos, 3700).await?;

    adelantar(&app, otra_tres, "tres")
        .await
        .assert_ok()
        .assert_exact_json(json!({ "position": 1, "status": "queued" }));
    // En el mismo segundo empatan y va primero la de id más bajo.
    adelanta_persona(&app, tres).await?.assert_ok();
    let lugares = async || -> laravel::Result<Vec<Option<i64>>> {
        Ok(vec![
            lugar(tres).await?,
            lugar(otra_tres).await?,
            lugar(dos).await?,
            lugar(uno).await?,
        ])
    };
    assert_eq!(lugares().await?, [Some(1), Some(2), Some(3), Some(4)]);
    assert_eq!(quien_adelanto(tres).await?.as_deref(), Some("person"));
    assert_eq!(quien_adelanto(otra_tres).await?.as_deref(), Some("agent"));

    // Repetirlo no cambia ni la fecha ni quién fue.
    let antes = reserva(tres).await?.advanced_at;
    app.travel(5.seconds());
    adelantar(&app, tres, "tres").await.assert_ok();
    let despues = reserva(tres).await?;
    assert_eq!(
        (despues.advanced_at, despues.advanced_by.as_deref()),
        (antes, Some("person"))
    );
    assert_eq!(lugares().await?, [Some(1), Some(2), Some(3), Some(4)]);

    // Las que corren siguen; la siguiente del proyecto hace la cola normal.
    assert_eq!(estado(corre).await?, "running");
    terminar(&app, corre, "finished").await.assert_ok();
    assert_eq!(estado(tres).await?, "running");
    let nueva = pide(&app, "1", "tres").await;
    assert_eq!((lugar(nueva).await?, quien_adelanto(nueva).await?), (Some(4), None));

    Ok(())
}

#[laravel::test]
async fn adelantar_reparte_de_nuevo(app: Application) -> laravel::Result<()> {
    ocupada(&app, "1").await?;
    let grande = pide(&app, "1", "uno").await;
    let mut chica = nueva("dos", 3000, 1, 1, json!({}));
    let espera = id(&pedir_nueva(&app, chica.clone()).await);
    assert_eq!(lugar(espera).await?, Some(2));

    // Cabía, pero le quitaba RAM a la grande.
    adelantar(&app, espera, "dos")
        .await
        .assert_ok()
        .assert_exact_json(json!({ "position": null, "status": "running" }));
    assert_eq!(lugar(grande).await?, Some(1));

    // Se puede pedir ya adelantada; esta no cabe.
    chica["ram_mb"] = json!(4000);
    chica["next"] = json!(true);
    pedir_nueva(&app, chica)
        .await
        .assert_created()
        .assert_json(json!({ "status": "queued", "position": 1 }));
    assert_eq!(lugar(grande).await?, Some(2));

    Ok(())
}

#[laravel::test]
async fn solo_la_persona_deshace(app: Application) -> laravel::Result<()> {
    ocupada(&app, "1").await?;
    let uno = pide(&app, "1", "uno").await;
    let dos = pide(&app, "1", "dos").await;

    // Deshacer una que nadie adelantó no cambia nada: el agente todavía puede.
    devolver(&app, dos).await?.assert_ok();
    assert_eq!(quien_adelanto(dos).await?, None);
    adelantar(&app, dos, "dos").await.assert_json(json!({ "position": 1 }));
    app.delete(format!("/api/ui/leases/{dos}/next"))
        .token("1")
        .await
        .assert_status(403);

    devolver(&app, dos)
        .await?
        .assert_ok()
        .assert_exact_json(json!({ "position": 2, "status": "queued" }));
    assert_eq!(lugar(uno).await?, Some(1));
    adelantar(&app, dos, "dos")
        .await
        .assert_status(409)
        .assert_exact_json(json!({ "message": "La persona devolvió esa prueba a la cola." }));
    assert_eq!(lugar(dos).await?, Some(2));
    adelanta_persona(&app, dos)
        .await?
        .assert_ok()
        .assert_exact_json(json!({ "position": 1, "status": "queued" }));

    Ok(())
}

#[laravel::test]
async fn que_no_se_puede_adelantar(app: Application) -> laravel::Result<()> {
    let corre = ocupada(&app, "1").await?;
    ocupada(&app, "2").await?;
    let ajena = pide(&app, "2", "uno").await;
    let uno = pide(&app, "1", "uno").await;

    for (id, estado, mensaje) in [
        (999, 404, "Esa prueba no existe en esta PC."),
        (ajena, 404, "Esa prueba no existe en esta PC."),
        (uno, 403, "Esa prueba es de otro agente."),
        (corre, 409, "Esa prueba ya no está esperando."),
    ] {
        adelantar(&app, id, "api")
            .await
            .assert_status(estado)
            .assert_exact_json(json!({ "message": mensaje }));
    }
    assert_eq!(quien_adelanto(uno).await?, None);
    for respuesta in [adelanta_persona(&app, corre).await?, devolver(&app, corre).await?] {
        respuesta
            .assert_status(409)
            .assert_exact_json(json!({ "message": "Esa prueba ya no está esperando." }));
    }
    adelanta_persona(&app, 999).await?.assert_not_found();
    devolver(&app, 999).await?.assert_not_found();
    // Un id que no es número: la ruta no existe, y se dice antes de pedir credencial.
    app.post("/api/v1/leases/x/next")
        .json(json!({}))
        .await
        .assert_not_found();
    app.post("/api/ui/leases/x/next").await.assert_not_found();

    Ok(())
}

/// Las reservas de `status` y del tablero, en ese orden.
async fn vistas(app: &Application, id: i64) -> laravel::Result<[Value; 2]> {
    let status = app.get("/api/v1/status").token("1").await.assert_ok().json();
    let tablero = app
        .get("/api/ui/board")
        .with_session(sesion().await?)
        .await
        .assert_ok()
        .json();

    Ok([status, tablero].map(|vista| {
        let filas = vista["leases"].as_array().expect("las reservas");
        let fila = filas.iter().find(|x| x["id"] == id).expect("la reserva");
        json!([
            fila["elapsed_s"],
            fila["remaining_s"],
            fila["estimate"],
            fila["advanced_by"]
        ])
    }))
}

#[laravel::test]
async fn cuanto_le_falta_a_cada_una(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    let sin = id(&pedir_nueva(&app, nueva("api", 100, 1, 9, json!({}))).await);
    let vieja = id(&pedir(&app, 100).await);
    app.travel(5.seconds());
    for id in [sin, vieja] {
        for vista in vistas(&app, id).await? {
            assert_eq!(vista, json!([5, null, "none", null]));
        }
    }
    Lease::query().delete().await?;

    // Con dos corridas nunca es más lenta de lo normal.
    for segundos in [60, 100] {
        corrida(&app, 1, Some(100), segundos, bien()).await;
    }
    let corre = id(&pedir_nueva(&app, nueva("api", 100, 1, 1, json!({}))).await);
    let ve = async |esperado: Value| -> laravel::Result<()> {
        latir(&app, corre).await.assert_ok();
        for vista in vistas(&app, corre).await? {
            assert_eq!(vista, esperado);
        }
        Ok(())
    };
    app.travel(20.seconds());
    ve(json!([20, 60, "ok", null])).await?;
    app.travel(60.seconds());
    ve(json!([80, null, "past", null])).await?;
    app.travel(60.seconds());
    ve(json!([140, null, "past", null])).await?;
    corrida(&app, 1, Some(100), 0, bien()).await;
    ve(json!([140, null, "slow", null])).await?;

    // La que espera trae quién la adelantó, sin tiempos.
    let espera = id(&pedir_nueva(&app, nueva("api", 9000, 1, 1, json!({ "ram_free_mb": 5000 }))).await);
    adelantar(&app, espera, "api").await.assert_ok();
    for vista in vistas(&app, espera).await? {
        assert_eq!(vista, json!([null, null, null, "agent"]));
    }
    devolver(&app, espera).await?.assert_ok();
    for vista in vistas(&app, espera).await? {
        assert_eq!(vista, json!([null, null, null, null]));
    }

    Ok(())
}

#[laravel::test]
async fn la_historia_se_lee_con_una_sola_consulta(app: Application) -> laravel::Result<()> {
    equipo(&app, "1").await?;
    let consultas = Arc::new(Mutex::new(0));
    let anota = consultas.clone();
    db::listen(move |consulta| {
        if consulta.sql.contains("test_stats") {
            *anota.lock().expect("el candado") += 1;
        }
    });
    for numero in 1..=4 {
        pedir_nueva(&app, nueva("api", 100, 1, numero, json!({})))
            .await
            .assert_json(json!({ "status": "running" }));
    }
    let antes = *consultas.lock().expect("el candado");
    app.get("/api/v1/status").token("1").await.assert_ok();
    // Una es de la limpieza, que mira si hay historia vieja.
    assert_eq!(*consultas.lock().expect("el candado") - antes, 2);

    Ok(())
}
