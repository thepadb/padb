use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("api_keys", |table| {
            table.timestamp("blocked_at").nullable();
            table.index(["prefix"]);
        })
        .await?;
    Ok(())
}
