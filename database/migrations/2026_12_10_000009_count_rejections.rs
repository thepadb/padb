use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0013.
    tx.query(
        "ALTER TABLE revisions ADD COLUMN counts_as_rejection boolean GENERATED ALWAYS AS (
            rejected_at IS NOT NULL
            AND NOT rejected_with_record
            AND (accepted_at IS NOT NULL OR rejected_by IS DISTINCT FROM contributor_id)
        ) STORED NOT NULL",
    )
    .statement()
    .await?;
    Ok(())
}
