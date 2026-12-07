// PROTOTYPE: the read-only role sees published tables only, never users or sessions. See ADR 0020.
use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("DO $$ BEGIN IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN GRANT USAGE ON SCHEMA public TO padb_read; GRANT SELECT ON parks, park_names, revisions TO padb_read; END IF; END $$")
        .statement()
        .await?;
    Ok(())
}
