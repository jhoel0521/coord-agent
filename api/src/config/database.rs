use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

/// La misma base de siempre: `DB_DATABASE` es la ruta del archivo de SQLite.
#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);
    let path = env
        .get::<String>("DB_DATABASE")
        .unwrap_or_else(|| "storage/app/database.sqlite".to_owned());
    database.add_connection(
        "sqlite",
        ConnectionConfig::new(format!(
            "sqlite://{path}?mode=rwc&journal_mode=wal&busy_timeout=5000&foreign_keys=true"
        )),
    );
    database.apply_env(env);
    database
}
