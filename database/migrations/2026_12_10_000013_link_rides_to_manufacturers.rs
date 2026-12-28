use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("rides", |table| {
            table.uuid("manufacturer_id").nullable();
            table
                .foreign(["manufacturer_id"])
                .references("manufacturers", ["id"])
                .restrict_on_delete();
            table.index(["manufacturer_id"]);
        })
        .await
}
