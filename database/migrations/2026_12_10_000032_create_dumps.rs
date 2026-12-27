use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0011.
    tx.schema()
        .create("dumps", |table| {
            table.uuid("id").primary();
            table.timestamp("created_at");
            table.text("cursor").nullable();
            table.jsonb("files");
        })
        .await?;
    // See ADR 0020.
    tx.query(
        "DO $$ BEGIN
            IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
                GRANT SELECT ON dumps TO padb_read;
            END IF;
        END $$",
    )
    .statement()
    .await?;
    Ok(())
}
