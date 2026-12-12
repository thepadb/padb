use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0016.
    tx.schema()
        .alter("parks", |table| {
            table.big_integer("version").default(0);
        })
        .await?;

    // See ADR 0012.
    tx.schema()
        .create("revisions", |table| {
            table.uuid("id").primary();
            table.enumeration("record_type", ["park"]);
            table.uuid("record_id");
            table.foreign_id("contributor_id").references("users");
            table.jsonb("changes");
            table.integer("schema_version");
            table.timestamp("created_at");
            table.timestamp("accepted_at");
            table.index(["record_type", "record_id", "id"]);
        })
        .await?;

    // See ADR 0020 and ADR 0021.
    tx.query(
        "CREATE VIEW public_revisions AS
         SELECT r.id, r.record_type, r.record_id, r.created_at, u.username AS author
         FROM revisions r JOIN users u ON u.id = r.contributor_id",
    )
    .statement()
    .await?;
    tx.query(
        "DO $$ BEGIN
            IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
                GRANT SELECT ON public_revisions TO padb_read;
            END IF;
        END $$",
    )
    .statement()
    .await?;
    Ok(())
}
