//! El monitor de cada PC: informar, mirar el detalle y darlo de baja.
use app::coord::fecha;
use app::models::{Credential, Host, Lease};
use app::testing::{agente, credencial, muestra, pc, puesto, sesion, who};
use laravel::db;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};

/// Una PC con un agente (`tok`) y el monitor (`mon`) conectados.
async fn equipo(app: &Application) -> laravel::Result<Host> {
    app.travel_to("2026-12-31T14:05:00Z".parse::<Timestamp>().expect("fecha"));
    let host = pc("tok").await?;
    credencial(host.id, "monitor", "mon").await?;

    Ok(host)
}

fn programa() -> Value {
    json!({ "name": "node", "group": "tests", "count": 5, "ram_mb": 900, "cpu_pct": 12.5 })
}

fn informe(tasks: Value) -> Value {
    let mut host = muestra();
    host["disk_free_mb"] = json!(500000);
    host["disk_busy_pct"] = json!(3);

    json!({ "host": host, "tasks": tasks })
}

async fn informar(app: &Application, body: Value) -> TestResponse {
    agente(app, "monitor", "mon", body).await
}

async fn detalle(app: &Application, id: i64) -> laravel::Result<Value> {
    Ok(app
        .get(format!("/api/ui/hosts/{id}"))
        .with_session(sesion().await?)
        .await
        .assert_ok()
        .json())
}

#[laravel::test]
async fn guarda_lo_que_informa_y_el_detalle_lo_muestra(app: Application) -> laravel::Result<()> {
    let host = equipo(&app).await?;
    informar(&app, informe(json!([programa()])))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "live": false }));

    let ahora = "2026-12-31T14:05:00.000000Z";
    app.get(format!("/api/ui/hosts/{}", host.id))
        .with_session(sesion().await?)
        .await
        .assert_ok()
        // Entera: `machine_id` no sale.
        .assert_exact_json(json!({
            "id": host.id, "name": "PC-tok", "os": "linux", "ram_total_mb": 64000, "ram_free_mb": 60000,
            "cpu_threads": 32, "cpu_pct": 5, "temp_c": 40, "seen_at": ahora,
            "monitor": true, "tasks_at": ahora, "disk_free_mb": 500000, "disk_busy_pct": 3,
            "tasks": [programa()],
        }));

    // Sin dato de disco, el anterior se borra.
    let mut sin_disco = informe(json!([]));
    sin_disco["host"]["disk_free_mb"] = Value::Null;
    sin_disco["host"]["disk_busy_pct"] = Value::Null;
    informar(&app, sin_disco).await.assert_ok();
    let vista = detalle(&app, host.id).await?;
    assert_eq!(
        (&vista["disk_free_mb"], &vista["disk_busy_pct"], &vista["tasks"]),
        (&Value::Null, &Value::Null, &json!([]))
    );

    Ok(())
}

#[laravel::test]
async fn el_pedido_vacio_no_escribe_datos(app: Application) -> laravel::Result<()> {
    let host = equipo(&app).await?;
    informar(&app, informe(json!([programa()]))).await.assert_ok();
    let antes = serde_json::to_value(Host::find_or_fail(host.id).await?)?;
    app.travel(30.seconds());

    informar(&app, json!({}))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "live": false }));

    assert_eq!(serde_json::to_value(Host::find_or_fail(host.id).await?)?, antes);

    Ok(())
}

#[laravel::test]
async fn rechaza_lo_que_no_cumple_el_contrato(app: Application) -> laravel::Result<()> {
    let host = equipo(&app).await?;
    for (campo, malo) in [
        ("name", json!("/usr/bin/node")),
        ("name", json!("C:\\node")),
        ("name", json!("")),
        ("name", json!("x".repeat(121))),
        ("group", json!("otros")),
        ("count", json!(0)),
        ("count", json!(100_001)),
        ("ram_mb", json!(-1)),
        ("cpu_pct", json!(100.5)),
        ("cpu_pct", Value::Null),
    ] {
        let mut uno = programa();
        uno[campo] = malo.clone();
        informar(&app, informe(json!([uno])))
            .await
            .assert_status(422)
            .assert_exact_json(
                json!({ "message": format!("Revise estos datos y vuelva a intentar: tasks.0.{campo}.") }),
            );
    }
    for (campo, malo) in [
        ("disk_free_mb", json!(100_000_001)),
        ("disk_free_mb", json!(-1)),
        ("disk_busy_pct", json!(101)),
        ("ram_free_mb", json!(-1)),
    ] {
        let mut body = informe(json!([]));
        body["host"][campo] = malo;
        informar(&app, body).await.assert_status(422);
    }
    informar(&app, informe(json!(vec![programa(); 41])))
        .await
        .assert_status(422);
    let todo = informe(json!([]));
    for (body, falta) in [
        (json!({ "host": todo["host"] }), "tasks"),
        (json!({ "tasks": [] }), "host"),
    ] {
        informar(&app, body)
            .await
            .assert_status(422)
            .assert_exact_json(json!({ "message": format!("Revise estos datos y vuelva a intentar: {falta}.") }));
    }
    assert!(Host::find_or_fail(host.id).await?.tasks_at.is_none());

    informar(&app, informe(json!(vec![programa(); 40]))).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn un_agente_no_informa_ni_da_de_baja(app: Application) -> laravel::Result<()> {
    equipo(&app).await?;
    for path in ["monitor", "monitor/remove"] {
        for body in [json!({}), informe(json!([]))] {
            agente(&app, path, "tok", body).await.assert_status(403);
        }
    }
    assert_eq!(Credential::query().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn el_reporte_de_un_agente_no_borra_lo_del_monitor(app: Application) -> laravel::Result<()> {
    let host = equipo(&app).await?;
    puesto(host.id, "api").await?;
    informar(&app, informe(json!([programa()]))).await.assert_ok();
    app.travel(1.minutes());

    // Un agente tampoco puede cambiarlos.
    let mut suya = muestra();
    suya["ram_free_mb"] = json!(1000);
    suya["disk_free_mb"] = json!(1);
    agente(
        &app,
        "report",
        "tok",
        json!({ "who": who("api"), "status": "working", "done": 0, "total": 0, "cards": [], "host": suya }),
    )
    .await
    .assert_ok();
    let corre = agente(
        &app,
        "leases",
        "tok",
        json!({ "who": who("api"), "label": "x", "ram_mb": 100, "cpu": 1, "host": suya }),
    )
    .await;
    corre.assert_created();

    let vista = detalle(&app, host.id).await?;
    assert_eq!(vista["ram_free_mb"], 1000);
    assert_eq!(vista["seen_at"], "2026-12-31T14:06:00.000000Z");
    assert_eq!(vista["tasks_at"], "2026-12-31T14:05:00.000000Z");
    assert_eq!(
        (&vista["disk_free_mb"], &vista["tasks"]),
        (&json!(500000), &json!([programa()]))
    );

    Ok(())
}

#[laravel::test]
async fn mientras_alguien_mira_el_monitor_lo_sabe(app: Application) -> laravel::Result<()> {
    let host = equipo(&app).await?;
    let otra = pc("tok-2").await?;
    let live = async || informar(&app, json!({})).await.assert_ok().json()["live"] == true;

    detalle(&app, otra.id).await?;
    assert!(!live().await, "miran otra PC");
    detalle(&app, host.id).await?;
    assert!(live().await);
    app.travel(29.seconds());
    assert!(live().await);
    app.travel(1.seconds());
    assert!(!live().await);

    // Dos personas: que una deje de mirar no apaga a la otra.
    detalle(&app, host.id).await?;
    app.travel(20.seconds());
    detalle(&app, host.id).await?;
    app.travel(20.seconds());
    assert!(live().await);

    Ok(())
}

#[laravel::test]
async fn una_lista_de_11_minutos_no_sale(app: Application) -> laravel::Result<()> {
    let host = equipo(&app).await?;
    let sin_datos = detalle(&app, host.id).await?;
    assert_eq!(
        (&sin_datos["monitor"], &sin_datos["tasks_at"], &sin_datos["tasks"]),
        (&json!(true), &Value::Null, &json!([]))
    );

    informar(&app, informe(json!([programa()]))).await.assert_ok();
    app.travel(10.minutes());
    assert_eq!(detalle(&app, host.id).await?["tasks"], json!([programa()]));
    app.travel(1.minutes());
    let vieja = detalle(&app, host.id).await?;
    assert_eq!(vieja["tasks"], json!([]));
    assert_eq!(
        (&vieja["disk_free_mb"], &vieja["disk_busy_pct"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(vieja["tasks_at"], "2026-12-31T14:05:00.000000Z");
    assert_eq!(vieja["ram_total_mb"], 64000);

    Ok(())
}

#[laravel::test]
async fn el_detalle_es_de_la_persona_y_de_una_pc_que_existe(app: Application) -> laravel::Result<()> {
    let host = equipo(&app).await?;
    app.get(format!("/api/ui/hosts/{}", host.id)).await.assert_status(401);
    app.get(format!("/api/ui/hosts/{}", host.id))
        .token("tok")
        .await
        .assert_status(403);
    for id in ["999", "x"] {
        app.get(format!("/api/ui/hosts/{id}"))
            .with_session(sesion().await?)
            .await
            .assert_not_found();
    }

    Ok(())
}

async fn vacias(id: i64) -> laravel::Result<bool> {
    let host = Host::find_or_fail(id).await?;

    Ok(host.tasks.is_none() && host.tasks_at.is_none() && host.disk_free_mb.is_none() && host.disk_busy_pct.is_none())
}

#[laravel::test]
async fn quitarlo_borra_la_credencial_y_los_datos(app: Application) -> laravel::Result<()> {
    let host = equipo(&app).await?;
    informar(&app, informe(json!([programa()]))).await.assert_ok();

    agente(&app, "monitor/remove", "mon", json!({}))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "removed": true }));

    informar(&app, json!({})).await.assert_status(401);
    app.get("/api/v1/status").token("tok").await.assert_ok();
    assert!(vacias(host.id).await?);
    let vista = detalle(&app, host.id).await?;
    assert_eq!(
        (&vista["monitor"], &vista["tasks_at"], &vista["ram_total_mb"]),
        (&json!(false), &Value::Null, &json!(64000))
    );

    Ok(())
}

#[laravel::test]
async fn una_pc_que_solo_tenia_el_monitor_sale_del_tablero(app: Application) -> laravel::Result<()> {
    let host = equipo(&app).await?;
    db::table("credentials")
        .filter(db::col("tool").ne("monitor"))
        .delete()
        .await?;

    agente(&app, "monitor/remove", "mon", json!({})).await.assert_ok();

    assert!(Host::find(host.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn revocar_desde_el_tablero(app: Application) -> laravel::Result<()> {
    let host = equipo(&app).await?;
    let station = puesto(host.id, "api").await?;
    let lease = create!(Lease {
        host_id: host.id,
        station_id: station.id,
        label: "e2e",
        ram_mb: 100,
        status: "running",
        ttl_seconds: 90,
        expires_at: fecha::ahora() + 1.hour(),
    })
    .await?;
    informar(&app, informe(json!([programa()]))).await.assert_ok();
    let quitar = async |tool: &str| -> laravel::Result<()> {
        let credential = Credential::query()
            .filter(Credential::tool.eq(tool))
            .first_or_fail()
            .await?;
        app.delete(format!("/api/ui/credentials/{}", credential.id))
            .with_session(sesion().await?)
            .await
            .assert_ok();
        Ok(())
    };

    quitar("monitor").await?;
    assert!(vacias(host.id).await?);
    assert_eq!(Lease::find_or_fail(lease.id).await?.status, "running");

    // Revocar a un agente no toca lo del monitor.
    credencial(host.id, "monitor", "mon").await?;
    informar(&app, informe(json!([programa()]))).await.assert_ok();
    quitar("claude-code").await?;
    assert!(!vacias(host.id).await?);

    Ok(())
}
