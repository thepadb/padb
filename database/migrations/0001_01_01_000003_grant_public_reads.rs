use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0020.
    tx.query(
        "DO $$ BEGIN
            IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
                GRANT USAGE ON SCHEMA public TO padb_read;
            END IF;
        END $$",
    )
    .statement()
    .await?;
    Ok(())
}
