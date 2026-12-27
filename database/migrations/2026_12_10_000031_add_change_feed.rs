use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0011 and ADR 0017. The defaults place earlier rows in the feed, and let the
    // previous release keep writing rows.
    for statement in [
        "ALTER TABLE changes
            ADD COLUMN transaction_id xid8 NOT NULL DEFAULT pg_current_xact_id(),
            ADD COLUMN changed_at timestamptz NOT NULL DEFAULT now()",
        "CREATE INDEX changes_transaction_id_id_index ON changes (transaction_id, id)",
        "INSERT INTO changes (record_type, record_id) SELECT 'park', id FROM parks ORDER BY id",
        // See ADR 0020.
        "DO $$ BEGIN
            IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
                GRANT SELECT ON changes TO padb_read;
            END IF;
        END $$",
    ] {
        tx.query(statement).statement().await?;
    }
    Ok(())
}
