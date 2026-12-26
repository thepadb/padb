use laravel::db::AnyTransaction;

// See ADR 0004.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("rides", |table| {
            table.uuid("relocated_from").nullable().unique();
            table
                .foreign(["relocated_from"])
                .references("rides", ["id"])
                .restrict_on_delete();
        })
        .await
}
