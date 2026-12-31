//! Lo que usó y tardó cada prueba que terminó bien, y el adelanto de las que esperan. La historia va
//! aparte porque las reservas se borran al día.
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("test_stats", |t| {
            t.id();
            t.foreign_id("host_id").constrained().cascade_on_delete();
            t.string("project");
            t.string("command_key").length(64);
            t.integer("peak_mb");
            t.integer("seconds").nullable();
            t.timestamp("created_at");
            t.index(["host_id", "project", "command_key", "id"]);
        })
        .await?;

    tx.schema()
        .alter("leases", |t| {
            t.string("command_key").length(64).nullable();
            t.timestamp("advanced_at").nullable();
            // agent, person o returned
            t.string("advanced_by").nullable();
        })
        .await
}
