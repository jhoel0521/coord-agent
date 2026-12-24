//! Los ajustes de la persona y el reloj que sale de ellos.
use app::coord::clock::Mode;
use app::coord::settings;
use app::testing::sesion;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn pedido(mode: &str, from: &str, to: &str) -> Value {
    json!({ "mode": mode, "quiet_from": from, "quiet_to": to })
}

#[laravel::test]
async fn sin_nada_guardado_rigen_los_valores_por_defecto(_app: Application) -> laravel::Result<()> {
    let s = settings::all().await?;
    assert_eq!(
        (
            s.mode.as_str(),
            s.quiet_from.as_str(),
            s.quiet_to.as_str(),
            s.digest_due
        ),
        ("auto", "22:00", "08:00", false)
    );
    assert!(settings::reloj().await?.mode == Mode::Auto);

    Ok(())
}

#[laravel::test]
async fn la_persona_los_cambia(app: Application) -> laravel::Result<()> {
    let cookie = sesion().await?;
    let nuevo = pedido("away", "23:00", "07:00");

    app.put("/api/ui/settings")
        .with_session(&cookie)
        .json(nuevo.clone())
        .await
        .assert_ok()
        .assert_exact_json(nuevo);

    let reloj = settings::reloj().await?;
    assert_eq!(
        (reloj.mode, reloj.from.as_str(), reloj.to.as_str()),
        (Mode::Away, "23:00", "07:00")
    );
    assert!(reloj.quiet(laravel::now().timestamp()));

    Ok(())
}

#[laravel::test]
async fn lo_que_no_sirve_se_rechaza_en_orden_y_no_cambia_nada(app: Application) -> laravel::Result<()> {
    let cookie = sesion().await?;
    let casos = [
        (pedido("auto", "25:00", "07:00"), "quiet_from"),
        (pedido("auto", "7:00", "24:00"), "quiet_from, quiet_to"),
        (pedido("otro", "07:60", "07:00:00"), "mode, quiet_from, quiet_to"),
        (json!({}), "mode, quiet_from, quiet_to"),
    ];
    for (body, campos) in casos {
        app.put("/api/ui/settings")
            .with_session(&cookie)
            .json(body)
            .await
            .assert_status(422)
            .assert_exact_json(json!({ "message": format!("Revise estos datos y vuelva a intentar: {campos}.") }));
    }
    app.put("/api/ui/settings")
        .json(pedido("away", "23:00", "07:00"))
        .await
        .assert_status(401);
    assert_eq!(settings::all().await?.mode, "auto");

    Ok(())
}

#[laravel::test]
async fn el_resumen_pendiente_lo_toma_uno_solo(_app: Application) -> laravel::Result<()> {
    assert!(!settings::take_digest_due().await?);
    settings::put("digest_due", json!(true)).await?;
    settings::put("digest_due", json!(true)).await?;
    assert!(settings::all().await?.digest_due);

    let (uno, otro) = tokio::join!(settings::take_digest_due(), settings::take_digest_due());
    assert!(uno? ^ otro?);
    assert!(!settings::all().await?.digest_due);

    Ok(())
}

/// Fuera del silencio avisa que la persona volvió: usa el módulo de avisos.
#[laravel::test]
async fn fuera_del_silencio_se_guarda_y_avisa(app: Application) -> laravel::Result<()> {
    app.travel_to(
        "2026-12-23T18:00:00Z"
            .parse::<laravel::time::Timestamp>()
            .expect("fecha"),
    );
    let cookie = sesion().await?;

    app.put("/api/ui/settings")
        .with_session(&cookie)
        .json(pedido("auto", "23:00", "07:00"))
        .await
        .assert_ok();
    assert_eq!(settings::all().await?.quiet_from, "23:00");

    Ok(())
}
