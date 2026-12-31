//! Lo que informa el monitor de cada PC. Los demás pedidos no tocan estas columnas.
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("hosts", |t| {
            t.json("tasks").nullable();
            // La hora de todo lo que manda el monitor, también del disco.
            t.timestamp("tasks_at").nullable();
            t.integer("disk_free_mb").nullable();
            t.float("disk_busy_pct").nullable();
        })
        .await
}
