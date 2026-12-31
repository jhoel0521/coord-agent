//! Sobre una base hecha por el PHP real (`fixtures/php.sqlite`, rehecha con `fixtures/crear.php`):
//! Rust solo le agrega lo nuevo, lee todo, compara bien las fechas y escribe en el mismo formato.
use app::coord::fecha;
use app::coord::leases;
use app::models::*;
use laravel::db;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

/// Cada prueba abre su propia copia.
fn sobre_php() -> Application {
    static NUMERO: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let numero = NUMERO.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let raiz = env!("CARGO_MANIFEST_DIR");
    let copia = format!("storage/app/prueba-php-{}-{numero}.sqlite", std::process::id());
    std::fs::copy(format!("{raiz}/tests/fixtures/php.sqlite"), format!("{raiz}/{copia}")).expect("copiar la base");

    app::testing::sin_migrar().with_env("DB_DATABASE", copia).create()
}

fn a_las(app: &Application, hora: &str) {
    app.travel_to(hora.parse::<Timestamp>().expect("fecha"));
}

/// El tipo y el texto tal como quedaron en el archivo.
async fn crudo(tabla: &str, columna: &str, id: i64) -> laravel::Result<String> {
    let sql = db::raw!(db::AssertSqlSafe(format!(
        "typeof({columna}) || ' ' || coalesce({columna}, '')"
    )));
    let texto = db::table(tabla)
        .filter(db::col("id").eq(id))
        .value::<String>(sql)
        .await?;

    Ok(texto.expect("la fila"))
}

async fn esquema() -> laravel::Result<Vec<String>> {
    let sql = db::raw!("type || ' ' || name || ' ' || coalesce(sql, '')");
    let mut todo = db::table("sqlite_master").order_by("name").pluck::<String>(sql).await?;
    let migraciones = db::table("migrations")
        .order_by("id")
        .pluck::<String>("migration")
        .await?;
    let tandas = db::table("migrations").order_by("id").pluck::<i64>("batch").await?;
    todo.extend(
        migraciones
            .iter()
            .zip(tandas)
            .map(|(nombre, tanda)| format!("{nombre} {tanda}")),
    );

    Ok(todo)
}

/// La base de PHP se pone al día como al arrancar el servidor.
async fn migrar(app: &Application) {
    app.command("migrate --force").await.assert_successful();
}

/// Las columnas de cada tabla, salvo la de migraciones.
async fn columnas() -> laravel::Result<Vec<(String, Vec<String>)>> {
    let sql = "SELECT m.name AS t, c.name AS c FROM sqlite_master m, pragma_table_info(m.name) c \
               WHERE m.type = 'table' AND m.name != 'migrations' ORDER BY m.name, c.cid";
    let mut tablas: Vec<(String, Vec<String>)> = Vec::new();
    for fila in db::connection("sqlite")?.query(sql).select().await? {
        let (tabla, columna) = (fila.try_get::<String>("t")?, fila.try_get::<String>("c")?);
        match tablas.last_mut() {
            Some((ultima, columnas)) if *ultima == tabla => columnas.push(columna),
            _ => tablas.push((tabla, vec![columna])),
        }
    }

    Ok(tablas)
}

/// Cada fila con el tipo y el valor exactos de esas columnas.
async fn filas(tablas: &[(String, Vec<String>)]) -> laravel::Result<Vec<String>> {
    let mut todo = Vec::new();
    for (tabla, columnas) in tablas {
        let valores: Vec<String> = columnas
            .iter()
            .map(|c| format!("typeof(\"{c}\") || ' ' || quote(\"{c}\")"))
            .collect();
        let sql = format!(
            "SELECT '{tabla} ' || {} AS v FROM \"{tabla}\" ORDER BY 1",
            valores.join(" || ', ' || ")
        );
        for fila in db::connection("sqlite")?.query(db::AssertSqlSafe(sql)).select().await? {
            todo.push(fila.try_get::<String>("v")?);
        }
    }
    // Estos contadores sí suben: las migraciones que se anotan y los hechos que salen de lo vigente.
    todo.retain(|f| {
        !f.starts_with("sqlite_sequence text 'migrations'") && !f.starts_with("sqlite_sequence text 'events'")
    });

    Ok(todo)
}

#[laravel::test(app = sobre_php)]
async fn las_migraciones_nuevas_solo_agregan(app: Application) -> laravel::Result<()> {
    let antes = esquema().await?;
    let tablas = columnas().await?;
    let datos = filas(&tablas).await?;
    assert!(datos.iter().any(|f| f.starts_with("decisions ")), "{datos:#?}");
    assert_eq!(
        antes.iter().filter(|l| l.starts_with("table ")).count(),
        12,
        "{antes:#?}"
    );

    migrar(&app).await;

    assert_eq!(filas(&tablas).await?, datos);
    let despues = esquema().await?;
    let nuevas: Vec<&String> = despues.iter().filter(|l| !antes.contains(l)).collect();
    let esperadas = [
        "table cards ",
        "table decisions ",
        "table events ",
        "index events_inbox ",
        "index events_station_id_author_client_id_unique ",
        "index events_station_id_id_index ",
        "index events_unread ",
        "table hosts ",
        "table leases ",
        "table stations ",
        "table test_stats ",
        "index test_stats_host_id_project_command_key_id_index ",
        "2026_12_24_000000_add_multiple_to_decisions_table ",
        "2026_12_31_000000_add_monitor_to_hosts_table ",
        "2026_12_31_000001_create_test_stats_table ",
        "2026_12_31_000002_create_events_table ",
    ];
    assert_eq!(nuevas.len(), esperadas.len(), "{nuevas:#?}");
    for (nueva, esperada) in nuevas.iter().zip(esperadas) {
        assert!(nueva.starts_with(esperada), "{nuevas:#?}");
    }
    // Cuatro migraciones, dos tablas y sus cinco índices; las otras cinco tablas ya estaban.
    assert_eq!(despues.len(), antes.len() + 11);
    let total = db::table("decisions").count().await?;
    assert_eq!(
        db::table("decisions")
            .filter(db::col("multiple").eq(false))
            .count()
            .await?,
        total
    );

    migrar(&app).await;
    assert_eq!(esquema().await?, despues);

    Ok(())
}

/// Lo vigente queda anotado en orden, unido a su fila y leído.
#[laravel::test(app = sobre_php)]
async fn lo_vigente_pasa_al_historial(app: Application) -> laravel::Result<()> {
    // Una cortada y una común por hacer, que la base de ejemplo no trae.
    for (key, col, dropped) in [("kill-9", "done", true), ("por-hacer", "todo", false)] {
        db::table("cards")
            .insert(db::values! {
                "station_id": 1, "key": key, "col": col, "title": key, "important": dropped, "dropped": dropped,
                "created_at": "2026-12-23 11:00:00", "updated_at": "2026-12-23 11:00:00",
            })
            .await?;
    }
    migrar(&app).await;

    let mut hechos: Vec<(i64, i64, String, Option<i64>, String)> = Vec::new();
    let sql = "SELECT id, station_id, kind, reply_to, created_at FROM events ORDER BY id";
    for h in db::connection("sqlite")?.query(sql).select().await? {
        hechos.push((
            h.try_get("id")?,
            h.try_get("station_id")?,
            h.try_get("kind")?,
            h.try_get("reply_to")?,
            h.try_get("created_at")?,
        ));
    }
    let de = |id: Option<i64>| hechos.iter().find(|h| Some(h.0) == id).map(|h| h.2.as_str());
    for decision in Decision::query().get().await? {
        assert_eq!(de(decision.event_id), Some("question"));
        let propios = |kind: &str| {
            hechos
                .iter()
                .filter(|h| h.2 == kind && h.3 == decision.event_id)
                .count()
        };
        assert_eq!(propios("answer"), usize::from(decision.answer.is_some()));
        assert_eq!(propios("applied"), usize::from(decision.applied_at.is_some()));
    }
    for card in Card::query().get().await? {
        let esperado = match (card.key.as_str(), card.col.as_str()) {
            ("kill-9", _) => Some("test_killed"),
            ("por-hacer", _) => None,
            (_, "doing") => Some("card_started"),
            _ => Some("card_done"),
        };
        assert_eq!(de(card.event_id), esperado, "{}", card.key);
        let leida = hechos.iter().any(|h| h.2 == "card_read" && h.3 == card.event_id);
        assert_eq!(leida, card.read_at.is_some(), "{}", card.key);
    }
    for station in Station::query().get().await? {
        let ultimo = hechos.iter().filter(|h| h.1 == station.id).map(|h| h.0).max();
        assert_eq!((station.last_event_id, station.read_event_id), (ultimo, ultimo));
    }
    assert!(hechos.is_sorted_by(|a, b| a.4[..19] <= b.4[..19]), "{hechos:?}");

    Ok(())
}

#[laravel::test(app = sobre_php)]
async fn todas_las_filas_se_leen(app: Application) -> laravel::Result<()> {
    migrar(&app).await;
    let hosts = Host::query().order_by(Host::id).get().await?;
    assert_eq!(hosts.len(), 2);
    assert_eq!(
        (hosts[0].cpu_pct, hosts[0].temp_c, hosts[1].cpu_pct),
        (Some(5.0), Some(40.5), None)
    );
    let json = serde_json::to_value(&hosts[0])?;
    assert_eq!(json["seen_at"], "2026-12-23T12:00:00.000000Z");
    assert_eq!(json["created_at"], "2026-12-23T12:00:00.000000Z");

    assert_eq!(Credential::all().await?[0].profile.as_deref(), Some("trabajo"));
    assert_eq!(
        fecha::json(LoginRequest::all().await?[0].expires_at),
        "2026-12-23T12:10:00.000000Z"
    );
    let station = Station::query().with(Station::host).first().await?.expect("el puesto");
    assert_eq!(
        (station.done, station.total, station.note.as_deref()),
        (2, 5, Some("Una línea\ny otra"))
    );
    let cards = Card::query().order_by(Card::position).get().await?;
    assert_eq!(cards[0].referencia.as_deref(), Some("https://tablero.example/issue/12"));
    assert!(cards[0].important && !cards[1].important && cards[1].read_at.is_some());

    let decisions = Decision::query().order_by(Decision::id).get().await?;
    let opciones = &decisions[0].options.0;
    assert_eq!(
        (opciones[0].label.as_str(), opciones[0].detail.as_deref()),
        ("Sí, ahora", Some("Por /ruta"))
    );
    let json = serde_json::to_value(&decisions[1])?;
    assert_eq!(json["answered_at"], "2026-12-23T12:00:00.123456Z");
    assert_eq!(json["created_at"], "2026-12-23T12:00:00.123456Z");
    assert!(decisions[0].urgent && decisions[2].applied_at.is_some());

    let cortada = Lease::query()
        .filter(Lease::label.eq("cortada"))
        .first()
        .await?
        .expect("la reserva");
    assert_eq!(cortada.exit_code, Some(-4294967295));
    assert_eq!(Lease::all().await?.len(), 5);
    assert_eq!(PushSubscription::all().await?.len(), 1);
    assert_eq!(PersonSession::all().await?.len(), 1);
    let digest = Setting::find("digest_due").await?.expect("el ajuste");
    assert_eq!(digest.value, "true");
    assert_eq!(Setting::find("mode").await?.expect("el ajuste").value, "\"away\"");

    Ok(())
}

/// Las filas son del mismo día, a minutos de «ahora»: con `T` en lugar de espacio fallaría aquí.
#[laravel::test(app = sobre_php)]
async fn filtrar_por_fecha_acierta_con_filas_de_php_y_de_rust(app: Application) -> laravel::Result<()> {
    migrar(&app).await;
    a_las(&app, "2026-12-23T12:00:00.5Z");
    let station = Station::query().first().await?.expect("el puesto");
    for (label, hora) in [
        ("rust-vencida", "2026-12-23 11:59:30"),
        ("rust-vigente", "2026-12-23 12:00:30"),
    ] {
        create!(Lease {
            host_id: station.host_id,
            station_id: station.id,
            label,
            ram_mb: 1,
            status: "running",
            ttl_seconds: 90,
            expires_at: fecha::leer(hora).expect("fecha"),
        })
        .await?;
    }
    let vencidas = Lease::query()
        .filter(Lease::status.eq("running") & Lease::expires_at.lt(fecha::ahora()))
        .order_by(Lease::expires_at)
        .pluck(Lease::label)
        .await?;
    assert_eq!(vencidas, ["ayer", "vencida", "rust-vencida"]);

    Ok(())
}

#[laravel::test(app = sobre_php)]
async fn lo_que_escribe_rust_queda_igual(app: Application) -> laravel::Result<()> {
    migrar(&app).await;
    a_las(&app, "2026-12-23T12:05:00.654321Z");
    let station = Station::query().first().await?.expect("el puesto");

    let lease = create!(Lease {
        host_id: station.host_id,
        station_id: station.id,
        label: "nueva",
        ram_mb: 1,
        ttl_seconds: 45,
        expires_at: fecha::ahora(),
    })
    .await?;
    assert_eq!(
        (lease.status.as_str(), lease.cpu, lease.heavy, lease.low_reads),
        ("queued", 1, false, 0)
    );
    assert_eq!(
        crudo("leases", "expires_at", lease.id).await?,
        "text 2026-12-23 12:05:00"
    );
    // Las marcas del framework llevan `T`: solo se muestran.
    assert_eq!(
        crudo("leases", "created_at", lease.id).await?,
        "text 2026-12-23T12:05:00.654321+00:00"
    );

    let cambiadas = Lease::query()
        .filter(Lease::id.eq(lease.id))
        .update()
        .ended_at(fecha::ahora())
        .await?;
    assert_eq!(cambiadas, 1);
    assert_eq!(crudo("leases", "ended_at", lease.id).await?, "text 2026-12-23 12:05:00");

    let mut decision = Decision::find(1).await?.expect("la pregunta");
    update!(decision {
        answer: "Sí",
        answered_at: fecha::ahora_us()
    })
    .await?;
    assert_eq!(
        crudo("decisions", "answered_at", 1).await?,
        "text 2026-12-23 12:05:00.654321"
    );

    let cookie = app::testing::sesion().await?;
    assert!(cookie["person_id"].is_string());
    let entradas = PersonSession::query()
        .filter(PersonSession::last_used_at.eq(fecha::ahora()))
        .count()
        .await?;
    assert_eq!(entradas, 1);

    Ok(())
}

/// Lo que PHP no toca: `updated_at` al leer una tarjeta o al cambiarla solo de lugar.
#[laravel::test(app = sobre_php)]
async fn se_puede_escribir_sin_mover_updated_at(app: Application) -> laravel::Result<()> {
    migrar(&app).await;
    a_las(&app, "2026-12-23T13:00:00Z");
    let antes = "text 2026-12-23 12:00:00";

    let mut card = Card::find(1).await?.expect("la tarjeta");
    let marca = card.updated_at;
    update!(card {
        title: card.title.clone()
    })
    .await?;
    assert_eq!(
        crudo("cards", "updated_at", 1).await?,
        antes,
        "sin cambios no se escribe"
    );
    update!(card {
        position: 7,
        updated_at: marca
    })
    .await?;
    // El mismo instante, con el formato del framework.
    let antes = "text 2026-12-23T12:00:00+00:00";
    assert_eq!(crudo("cards", "updated_at", 1).await?, antes);
    assert_eq!(crudo("cards", "position", 1).await?, "integer 7");

    db::table("cards")
        .filter(db::col("id").eq(1))
        .update(db::values! { "read_at": fecha::ahora() })
        .await?;
    assert_eq!(crudo("cards", "read_at", 1).await?, "text 2026-12-23 13:00:00");
    assert_eq!(crudo("cards", "updated_at", 1).await?, antes);

    update!(card { position: 8 }).await?;
    assert_ne!(crudo("cards", "updated_at", 1).await?, antes);
    assert_eq!(leases::gb(1536), "1,5");

    Ok(())
}

#[laravel::test(app = sobre_php)]
async fn borrar_una_pc_borra_en_cascada(app: Application) -> laravel::Result<()> {
    migrar(&app).await;
    let llaves = db::table("pragma_foreign_keys").value::<i64>("foreign_keys").await?;
    assert_eq!(llaves, Some(1));

    Host::find(1).await?.expect("la PC").delete().await?;
    for tabla in ["credentials", "stations", "cards", "decisions", "leases"] {
        assert_eq!(db::table(tabla).count().await?, 0, "{tabla}");
    }
    assert_eq!(Host::query().count().await?, 1);

    Ok(())
}

/// Columnas, índices y llaves foráneas de la base abierta. Los nombres de tipo y las comillas de los
/// valores por defecto difieren entre los dos frameworks.
async fn forma() -> laravel::Result<Vec<String>> {
    let consultas = [
        r#"SELECT m.name || '.' || c.name || ' notnull=' || c."notnull" || ' pk=' || c.pk || ' default=' ||
           coalesce(trim(c.dflt_value, '''()'), '') AS v
           FROM sqlite_master m, pragma_table_info(m.name) c WHERE m.type = 'table'"#,
        r#"SELECT m.name || ' indice unique=' || i."unique" || ' ' ||
           (SELECT group_concat(name) FROM pragma_index_info(i.name)) AS v
           FROM sqlite_master m, pragma_index_list(m.name) i WHERE m.type = 'table'"#,
        r#"SELECT m.name || ' fk ' || f."from" || ' ' || f."table" || ' ' || f.on_delete AS v
           FROM sqlite_master m, pragma_foreign_key_list(m.name) f WHERE m.type = 'table'"#,
    ];
    let mut todo = Vec::new();
    for sql in consultas {
        for fila in db::connection("sqlite")?.query(sql).select().await? {
            todo.push(fila.try_get::<String>("v")?);
        }
    }
    todo.sort();

    Ok(todo)
}

#[laravel::test]
async fn una_instalacion_nueva_queda_como_la_de_php(app: Application) -> laravel::Result<()> {
    let nueva = forma().await?;
    assert!(nueva.len() > 100, "{nueva:#?}");
    let php = sobre_php();
    let vieja = php
        .scope(async || {
            migrar(&php).await;
            forma().await
        })
        .await?;
    assert_eq!(nueva, vieja);
    drop(app);

    Ok(())
}
