use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Never granted to `padb_read`. See ADR 0020.
    tx.schema()
        .create("api_keys", |table| {
            table.uuid("id").primary();
            table
                .foreign_id("user_id")
                .references("users")
                .cascade_on_delete();
            table.string("name").length(60);
            table.string("prefix");
            table.string("hash").unique();
            table.timestamp("created_at");
            table.timestamp("last_used_at").nullable();
            table.timestamp("revoked_at").nullable();
            table.index(["user_id"]);
        })
        .await?;
    Ok(())
}
