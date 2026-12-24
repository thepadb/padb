use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0012 and ADR 0024.
    tx.schema()
        .create("manufacturers", |table| {
            table.uuid("id").primary();
            table.text("name");
            table.text("country").nullable();
            table.big_integer("version").default(0);
            table.timestamp("created_at");
            table.timestamp("updated_at");
        })
        .await?;
    tx.schema()
        .create("manufacturer_name_histories", |table| {
            table.id();
            table
                .foreign_uuid("manufacturer_id")
                .references("manufacturers")
                .cascade_on_delete();
            table.integer("position");
            table.text("name");
            table.date("first_used_date").nullable();
            table
                .enumeration("first_used_precision", ["year", "month", "day"])
                .nullable();
            table.unique(["manufacturer_id", "position"]);
            table.check(
                "manufacturer_name_histories_position_not_negative",
                col("position").ge(0),
            );
        })
        .await?;
    for statement in [
        "ALTER TABLE manufacturers ADD CONSTRAINT manufacturers_name_not_blank CHECK (name ~ '\\S')",
        "ALTER TABLE manufacturers ADD CONSTRAINT manufacturers_country_is_alpha_2 CHECK (country ~ '^[A-Z]{2}$')",
        "ALTER TABLE manufacturer_name_histories ADD CONSTRAINT manufacturer_name_histories_name_not_blank CHECK (name ~ '\\S')",
        "ALTER TABLE manufacturer_name_histories ADD CONSTRAINT manufacturer_name_histories_first_used_both_or_neither
         CHECK ((first_used_date IS NULL) = (first_used_precision IS NULL))",
        "ALTER TABLE manufacturer_name_histories ADD CONSTRAINT manufacturer_name_histories_first_used_canonical
         CHECK (first_used_precision IS NULL OR first_used_precision = 'day'
         OR (first_used_precision = 'month' AND EXTRACT(DAY FROM first_used_date) = 1)
         OR (first_used_precision = 'year' AND EXTRACT(MONTH FROM first_used_date) = 1 AND EXTRACT(DAY FROM first_used_date) = 1))",
    ] {
        tx.query(statement).statement().await?;
    }
    for statement in [
        "ALTER TABLE revisions DROP CONSTRAINT revisions_record_type_check,
         ADD CONSTRAINT revisions_record_type_check CHECK (record_type IN ('park', 'manufacturer'))",
        "ALTER TABLE changes DROP CONSTRAINT changes_record_type_check,
         ADD CONSTRAINT changes_record_type_check CHECK (record_type IN ('park', 'manufacturer'))",
    ] {
        tx.query(statement).statement().await?;
    }

    // See ADR 0020.
    tx.query(
        "DO $$ BEGIN
            IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
                GRANT SELECT ON manufacturers, manufacturer_name_histories TO padb_read;
            END IF;
        END $$",
    )
    .statement()
    .await?;
    Ok(())
}
