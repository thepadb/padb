use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0011.
    tx.schema()
        .create("changes", |table| {
            table.id();
            table.enumeration("record_type", ["park"]);
            table.uuid("record_id");
        })
        .await
}
