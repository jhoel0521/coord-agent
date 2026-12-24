//! Las preguntas que admiten varias opciones. Las que ya existen quedan de una sola.
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("decisions", |t| {
            t.boolean("multiple").default(false);
        })
        .await
}
