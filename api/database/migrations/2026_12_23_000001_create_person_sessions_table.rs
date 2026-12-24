//! Las entradas de la persona que siguen vigentes: salir borra la suya.
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("person_sessions", |t| {
            t.string("id_hash").length(64).primary();
            t.timestamp("last_used_at");
        })
        .await
}
