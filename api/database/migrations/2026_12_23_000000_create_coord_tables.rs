//! El mismo esquema que creó PHP: sobre una base suya esta migración no corre.
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("settings", |t| {
            t.string("key").primary();
            t.text("value");
        })
        .await?;

    tx.schema()
        .create("push_subscriptions", |t| {
            t.id();
            t.string("endpoint").length(700).unique();
            t.string("p256dh");
            t.string("auth");
            t.timestamps();
        })
        .await?;

    tx.schema()
        .create("hosts", |t| {
            t.id();
            t.string("machine_id").unique();
            t.string("name");
            t.string("os").nullable();
            t.integer("ram_total_mb").nullable();
            t.integer("ram_free_mb").nullable();
            t.integer("cpu_threads").nullable();
            t.float("cpu_pct").nullable();
            t.float("temp_c").nullable();
            t.integer("margin_mb").default(3072);
            t.integer("max_temp").default(85);
            t.timestamp("seen_at").nullable();
            t.timestamps();
        })
        .await?;

    tx.schema()
        .create("credentials", |t| {
            t.id();
            t.foreign_id("host_id").constrained().cascade_on_delete();
            t.string("tool");
            t.string("profile").nullable();
            t.string("token_hash").length(64).unique();
            t.timestamp("last_used_at").nullable();
            t.timestamps();
            t.unique(["host_id", "tool"]);
        })
        .await?;

    tx.schema()
        .create("login_requests", |t| {
            t.id();
            t.string("device_code_hash").length(64).unique();
            t.string("user_code").unique();
            t.string("machine_id");
            t.string("host_name");
            t.string("os");
            t.string("tool");
            t.string("profile").nullable();
            t.string("status").default("pending"); // pending, approved, rejected, delivered
            t.timestamp("expires_at");
            t.timestamps();
        })
        .await?;

    tx.schema()
        .create("stations", |t| {
            t.id();
            t.foreign_id("host_id").constrained().cascade_on_delete();
            t.string("root").length(2000);
            t.string("section");
            t.string("project");
            t.string("goal").length(120);
            t.string("tool");
            t.string("provider").nullable();
            t.string("model").nullable();
            t.string("profile").nullable();
            t.string("branch").nullable();
            t.string("session");
            t.string("status").default("working");
            t.text("note").nullable();
            t.integer("done").default(0);
            t.integer("total").default(0);
            t.timestamp("reported_at").nullable();
            t.timestamp("seen_at").nullable();
            t.timestamps();
            t.unique(["host_id", "root", "section"]);
        })
        .await?;

    tx.schema()
        .create("cards", |t| {
            t.id();
            t.foreign_id("station_id").constrained().cascade_on_delete();
            t.string("key");
            t.string("col"); // doing, todo, done
            t.boolean("important").default(false);
            t.string("title").length(120);
            t.text("summary").nullable();
            t.text("section").nullable();
            t.text("eta").nullable();
            t.text("ref").nullable();
            t.integer("position").default(0);
            // El último reporte ya no la trae: sigue solo si es importante y no se leyó.
            t.boolean("dropped").default(false);
            t.timestamp("read_at").nullable();
            t.timestamps();
            t.unique(["station_id", "key"]);
        })
        .await?;

    tx.schema()
        .create("decisions", |t| {
            t.id();
            t.foreign_id("station_id").constrained().cascade_on_delete();
            t.string("key");
            t.text("question");
            t.text("context").nullable();
            t.text("example").nullable();
            t.json("options");
            t.boolean("urgent").default(false);
            t.text("answer").nullable();
            t.timestamp("answered_at").precision(6).nullable();
            t.text("result").nullable();
            t.timestamp("applied_at").nullable();
            t.timestamps();
            t.unique(["station_id", "key"]);
        })
        .await?;

    tx.schema()
        .create("leases", |t| {
            t.id();
            t.foreign_id("host_id").constrained().cascade_on_delete();
            t.foreign_id("station_id").constrained().cascade_on_delete();
            t.string("sub").nullable();
            t.string("label").length(120);
            t.integer("ram_mb");
            t.integer("cpu").default(1);
            t.boolean("heavy").default(false);
            // queued, running, finished, killed, cancelled, expired, lost
            t.string("status").default("queued");
            t.string("reason").nullable();
            t.integer("position").nullable();
            t.integer("used_mb").nullable();
            t.integer("peak_mb").nullable();
            t.integer("exit_code").nullable();
            t.integer("low_reads").default(0); // latidos seguidos con la PC casi sin RAM
            t.integer("ttl_seconds");
            t.timestamp("expires_at");
            t.timestamp("queued_at").nullable();
            t.timestamp("started_at").nullable();
            t.timestamp("kill_at").nullable();
            t.timestamp("ended_at").nullable();
            t.timestamps();
            t.index(["host_id", "status"]);
        })
        .await
}
