use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0012 and ADR 0024.
    tx.schema()
        .create("ride_models", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("manufacturer_id").references("manufacturers");
            table.text("name");
            table.enumeration("category", ["coaster", "flat", "dark", "water", "transport"]).nullable();
            table.integer("min_height_cm").nullable();
            table.integer("max_height_cm").nullable();
            table.index(["manufacturer_id"]);
            table.big_integer("version").default(0);
            table.timestamp("created_at");
            table.timestamp("updated_at");
        })
        .await?;
    tx.schema()
        .create("ride_model_name_histories", |table| {
            table.id();
            table
                .foreign_uuid("ride_model_id")
                .references("ride_models")
                .cascade_on_delete();
            table.integer("position");
            table.text("name");
            table.date("first_used_date").nullable();
            table
                .enumeration("first_used_precision", ["year", "month", "day"])
                .nullable();
            table.unique(["ride_model_id", "position"]);
            table.check(
                "ride_model_name_histories_position_not_negative",
                col("position").ge(0),
            );
        })
        .await?;
    for statement in [
        "ALTER TABLE ride_models ADD CONSTRAINT ride_models_name_not_blank CHECK (name ~ '\\S')",
        "ALTER TABLE ride_models ADD CONSTRAINT ride_models_min_height_cm_positive CHECK (min_height_cm IS NULL OR min_height_cm > 0)",
        "ALTER TABLE ride_models ADD CONSTRAINT ride_models_max_height_cm_positive CHECK (max_height_cm IS NULL OR max_height_cm > 0)",
        "ALTER TABLE ride_models ADD CONSTRAINT ride_models_height_range_valid CHECK (min_height_cm IS NULL OR max_height_cm IS NULL OR min_height_cm <= max_height_cm)",
        "ALTER TABLE ride_model_name_histories ADD CONSTRAINT ride_model_name_histories_name_not_blank CHECK (name ~ '\\S')",
        "ALTER TABLE ride_model_name_histories ADD CONSTRAINT ride_model_name_histories_first_used_both_or_neither
         CHECK ((first_used_date IS NULL) = (first_used_precision IS NULL))",
        "ALTER TABLE ride_model_name_histories ADD CONSTRAINT ride_model_name_histories_first_used_canonical
         CHECK (first_used_precision IS NULL OR first_used_precision = 'day'
         OR (first_used_precision = 'month' AND EXTRACT(DAY FROM first_used_date) = 1)
         OR (first_used_precision = 'year' AND EXTRACT(MONTH FROM first_used_date) = 1 AND EXTRACT(DAY FROM first_used_date) = 1))",
    ] {
        tx.query(statement).statement().await?;
    }
    for statement in [
        "ALTER TABLE revisions DROP CONSTRAINT revisions_record_type_check,
         ADD CONSTRAINT revisions_record_type_check CHECK (record_type IN ('park', 'manufacturer', 'ride', 'ride_model'))",
        "ALTER TABLE changes DROP CONSTRAINT changes_record_type_check,
         ADD CONSTRAINT changes_record_type_check CHECK (record_type IN ('park', 'manufacturer', 'ride', 'ride_model'))",
    ] {
        tx.query(statement).statement().await?;
    }

    tx.schema()
        .alter("rides", |table| {
            table.uuid("ride_model_id").nullable();
            table
                .foreign(["ride_model_id"])
                .references("ride_models", ["id"])
                .restrict_on_delete();
            table.index(["ride_model_id"]);
        })
        .await?;

    // See ADR 0020.
    tx.query(
        "DO $$ BEGIN
            IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
                GRANT SELECT ON ride_models, ride_model_name_histories TO padb_read;
            END IF;
        END $$",
    )
    .statement()
    .await?;
    Ok(())
}
