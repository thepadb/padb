use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0005 and ADR 0024.
    for (parent, subtype, parent_id) in [
        ("rides", "ride_coasters", "ride_id"),
        ("ride_models", "ride_model_coasters", "ride_model_id"),
    ] {
        tx.schema()
            .alter(parent, |table| {
                table.unique(["id", "category"]);
            })
            .await?;
        tx.schema()
            .create(subtype, |table| {
                table.uuid(parent_id).primary();
                table.text("category").default("coaster");
                table.check(
                    format!("{subtype}_category_check"),
                    col("category").eq("coaster"),
                );
                for field in ["height_m", "drop_m", "length_m", "top_speed_kmh"] {
                    table.double(field).nullable();
                    table.check(format!("{subtype}_{field}_positive"), col(field).gt(0));
                }
                table.integer("inversions").nullable();
                table.check(
                    format!("{subtype}_inversions_not_negative"),
                    col("inversions").ge(0),
                );
                table.boolean("launched").nullable();
                table
                    .foreign([parent_id, "category"])
                    .references(parent, ["id", "category"])
                    .cascade_on_delete();
            })
            .await?;
    }

    // See ADR 0020.
    tx.query(
        "DO $$ BEGIN
            IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
                GRANT SELECT ON ride_coasters, ride_model_coasters TO padb_read;
            END IF;
        END $$",
    )
    .statement()
    .await?;
    Ok(())
}
