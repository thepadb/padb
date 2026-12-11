use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0013.
    tx.schema()
        .alter("users", |table| {
            table.timestamp("banned_at").nullable();
            table.foreign_id("banned_by").nullable().references("users");
            table.timestamp("role_changed_at").nullable();
            table.foreign_id("role_changed_by").nullable().references("users");
        })
        .await?;
    tx.query(
        "ALTER TABLE users
            ADD CONSTRAINT users_ban CHECK ((banned_at IS NULL) = (banned_by IS NULL)),
            ADD CONSTRAINT users_role_change CHECK ((role_changed_at IS NULL) = (role_changed_by IS NULL))",
    )
    .statement()
    .await?;
    Ok(())
}
