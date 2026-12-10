use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0013 and ADR 0021.
    tx.schema()
        .alter("users", |table| {
            table.timestamp("joined_at").nullable();
            table
                .enumeration("role", ["contributor", "trusted_contributor", "moderator", "admin"])
                .default("contributor");
        })
        .await?;

    tx.query("UPDATE users SET joined_at = terms_accepted_at WHERE terms_accepted_at IS NOT NULL")
        .statement()
        .await?;

    tx.query(
        "INSERT INTO users (public_id, name, username, created_at, updated_at)
         VALUES (CAST($1 AS uuid), '', 'system', now(), now())
         ON CONFLICT (lower(username)) DO NOTHING",
    )
    .bind(laravel::str::uuid7().to_string())
    .statement()
    .await?;

    tx.schema()
        .alter("revisions", |table| {
            table.index(["contributor_id", "id"]);
        })
        .await?;

    // See ADR 0020 and ADR 0021.
    tx.query(
        "CREATE OR REPLACE VIEW public_revisions AS
         SELECT r.id, r.record_type, r.record_id, r.created_at, u.username AS author,
                u.public_id AS author_public_id
         FROM revisions r JOIN users u ON u.id = r.contributor_id",
    )
    .statement()
    .await?;
    tx.query(
        "DO $$ BEGIN
            IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
                GRANT SELECT (created_at, joined_at, role) ON users TO padb_read;
            END IF;
        END $$",
    )
    .statement()
    .await?;
    Ok(())
}
