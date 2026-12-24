use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0012 and ADR 0020.
    tx.query(
        "CREATE OR REPLACE VIEW public_revisions AS
         SELECT r.id, r.record_type, r.record_id, r.created_at, u.username AS author,
                u.public_id AS author_public_id, r.state,
                CASE WHEN r.erased_at IS NULL THEN r.rejected_reason ELSE (
                    SELECT creation.rejected_reason FROM revisions creation
                    WHERE creation.record_type = r.record_type AND creation.record_id = r.record_id
                    ORDER BY creation.id LIMIT 1
                ) END AS rejected_reason,
                r.superseded_fields,
                r.erased_at, eraser.username AS erased_by,
                coalesce(r.rejected_by = r.contributor_id AND r.accepted_at IS NULL
                    AND NOT r.rejected_with_record, false) AS withdrawn,
                r.accepted_at IS NOT NULL AS was_accepted, r.rejected_at,
                CASE WHEN r.erased_at IS NULL AND r.accepted_at IS NOT NULL
                    AND NOT jsonb_exists(r.superseded_fields, 'name')
                    THEN r.changes -> 'name' ->> 'to' END AS former_name
         FROM revisions r JOIN users u ON u.id = r.contributor_id
         LEFT JOIN users eraser ON eraser.id = r.erased_by",
    )
    .statement()
    .await?;
    Ok(())
}
