use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0013.
    tx.schema()
        .alter("users", |table| {
            table.timestamp("review_passed_at").nullable();
        })
        .await?;
    tx.query("UPDATE users SET review_passed_at = now() WHERE terms_accepted_at IS NOT NULL")
        .statement()
        .await?;

    // See ADR 0012.
    tx.schema()
        .alter("revisions", |table| {
            table.foreign_id("accepted_by").nullable().references("users");
            table.foreign_id("rejected_by").nullable().references("users");
            table.timestamp("rejected_at").nullable();
            table.text("rejected_reason").nullable();
            table.foreign_id("erased_by").nullable().references("users");
            table.timestamp("erased_at").nullable();
        })
        .await?;
    tx.query(
        "ALTER TABLE revisions
            ALTER COLUMN accepted_at DROP NOT NULL,
            ADD COLUMN superseded_fields jsonb NOT NULL DEFAULT '[]',
            ADD COLUMN kept_fields jsonb NOT NULL DEFAULT '[]',
            ADD COLUMN rejected_with_record boolean NOT NULL DEFAULT false,
            ADD COLUMN state text GENERATED ALWAYS AS (
                CASE WHEN rejected_at IS NOT NULL THEN 'rejected'
                     WHEN accepted_at IS NOT NULL THEN 'accepted'
                     ELSE 'pending' END
            ) STORED NOT NULL,
            ADD CONSTRAINT revisions_acceptance CHECK (accepted_by IS NULL OR accepted_at IS NOT NULL),
            ADD CONSTRAINT revisions_superseded_fields CHECK (
                accepted_at IS NOT NULL OR superseded_fields = '[]'),
            ADD CONSTRAINT revisions_kept_fields CHECK (
                (accepted_at IS NOT NULL AND rejected_at IS NOT NULL) OR kept_fields = '[]'),
            ADD CONSTRAINT revisions_rejection CHECK (
                (rejected_by IS NULL) = (rejected_at IS NULL)
                AND (rejected_at IS NOT NULL OR (rejected_reason IS NULL AND NOT rejected_with_record))
            AND (rejected_at IS NULL OR accepted_at IS NULL OR rejected_at >= accepted_at)
            AND (NOT rejected_with_record OR accepted_at IS NULL)
            ),
            ADD CONSTRAINT revisions_erasure CHECK ((erased_by IS NULL) = (erased_at IS NULL))",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE OR REPLACE VIEW public_revisions AS
         SELECT r.id, r.record_type, r.record_id, r.created_at, u.username AS author,
                u.public_id AS author_public_id, r.state,
                CASE WHEN r.erased_at IS NULL THEN r.rejected_reason ELSE (
                    SELECT creation.rejected_reason FROM revisions creation
                    WHERE creation.record_id = r.record_id ORDER BY creation.id LIMIT 1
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
