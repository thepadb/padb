use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0013.
    tx.schema().alter("users", |table| {
        table.big_integer("session_version").default(0);
    }).await
}
