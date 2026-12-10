use laravel::db::AnyTransaction;
use laravel::str;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0021.
    tx.schema().alter("users", |table| {
        table.uuid("public_id").nullable().unique();
        table.string("username").length(30).nullable();
        table.timestamp("terms_accepted_at").nullable();
        table.string("terms_version").nullable();
    }).await?;

    for row in tx.query("SELECT id FROM users").select().await? {
        let id: i64 = row.try_get("id")?;
        tx.query("UPDATE users SET public_id = CAST($1 AS uuid) WHERE id = $2")
            .bind(str::uuid7().to_string()).bind(id).statement().await?;
    }
    tx.query("ALTER TABLE users ALTER COLUMN public_id SET NOT NULL, ALTER COLUMN email DROP NOT NULL, ALTER COLUMN password DROP NOT NULL").statement().await?;
    tx.query("CREATE UNIQUE INDEX users_username_lower_unique ON users (lower(username))").statement().await?;
    tx.query("ALTER TABLE users ADD CONSTRAINT users_terms_together CHECK ((terms_version IS NULL) = (terms_accepted_at IS NULL)), ADD CONSTRAINT users_onboarded_has_name CHECK (terms_accepted_at IS NULL OR username IS NOT NULL)").statement().await?;
    tx.query("DO $$ BEGIN
        IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
            GRANT SELECT (public_id, username, terms_accepted_at, terms_version) ON users TO padb_read;
        END IF;
    END $$").statement().await?;
    Ok(())
}
