use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0004, ADR 0005, ADR 0012 and ADR 0024.
    tx.schema()
        .create("rides", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("park_id").references("parks");
            table.uuid("area_id").nullable();
            table.text("name");
            table.enumeration("category", ["coaster", "flat", "dark", "water", "transport"]);
            table.integer("min_height_cm").nullable();
            table.integer("max_height_cm").nullable();
            table.big_integer("version").default(0);
            table.timestamp("created_at");
            table.timestamp("updated_at");
            table.index(["park_id"]);
            table.index(["area_id"]);
            table.index(["category"]);
        })
        .await?;
    tx.schema()
        .create("ride_name_histories", |table| {
            table.id();
            table
                .foreign_uuid("ride_id")
                .references("rides")
                .cascade_on_delete();
            table.integer("position");
            table.text("name");
            table.date("first_used_date").nullable();
            table
                .enumeration("first_used_precision", ["year", "month", "day"])
                .nullable();
            table.unique(["ride_id", "position"]);
            table.check(
                "ride_name_histories_position_not_negative",
                col("position").ge(0),
            );
        })
        .await?;
    tx.schema()
        .create("ride_status_histories", |table| {
            table.id();
            table
                .foreign_uuid("ride_id")
                .references("rides")
                .cascade_on_delete();
            table.integer("position");
            table.enumeration(
                "status",
                [
                    "announced",
                    "under_construction",
                    "operating",
                    "refurbishing",
                    "sbno",
                    "closed",
                    "demolished",
                    "relocated",
                ],
            );
            table.date("began_date").nullable();
            table
                .enumeration("began_precision", ["year", "month", "day"])
                .nullable();
            table.unique(["ride_id", "position"]);
            table.check(
                "ride_status_histories_position_not_negative",
                col("position").ge(0),
            );
        })
        .await?;
    for statement in [
        "ALTER TABLE rides ADD CONSTRAINT rides_area_id_fkey FOREIGN KEY (area_id) REFERENCES areas(id)",
        "ALTER TABLE rides ADD CONSTRAINT rides_name_not_blank CHECK (name ~ '\\S')",
        "ALTER TABLE rides ADD CONSTRAINT rides_min_height_cm_positive CHECK (min_height_cm IS NULL OR min_height_cm > 0)",
        "ALTER TABLE rides ADD CONSTRAINT rides_max_height_cm_positive CHECK (max_height_cm IS NULL OR max_height_cm > 0)",
        "ALTER TABLE rides ADD CONSTRAINT rides_height_range_valid CHECK (min_height_cm IS NULL OR max_height_cm IS NULL OR min_height_cm <= max_height_cm)",
        "ALTER TABLE ride_name_histories ADD CONSTRAINT ride_name_histories_name_not_blank CHECK (name ~ '\\S')",
        "ALTER TABLE ride_name_histories ADD CONSTRAINT ride_name_histories_first_used_both_or_neither
         CHECK ((first_used_date IS NULL) = (first_used_precision IS NULL))",
        "ALTER TABLE ride_name_histories ADD CONSTRAINT ride_name_histories_first_used_canonical
         CHECK (first_used_precision IS NULL OR first_used_precision = 'day'
         OR (first_used_precision = 'month' AND EXTRACT(DAY FROM first_used_date) = 1)
         OR (first_used_precision = 'year' AND EXTRACT(MONTH FROM first_used_date) = 1 AND EXTRACT(DAY FROM first_used_date) = 1))",
        "ALTER TABLE ride_status_histories ADD CONSTRAINT ride_status_histories_began_both_or_neither
         CHECK ((began_date IS NULL) = (began_precision IS NULL))",
        "ALTER TABLE ride_status_histories ADD CONSTRAINT ride_status_histories_began_canonical
         CHECK (began_precision IS NULL OR began_precision = 'day'
         OR (began_precision = 'month' AND EXTRACT(DAY FROM began_date) = 1)
         OR (began_precision = 'year' AND EXTRACT(MONTH FROM began_date) = 1 AND EXTRACT(DAY FROM began_date) = 1))",
    ] {
        tx.query(statement).statement().await?;
    }
    for statement in [
        "ALTER TABLE revisions DROP CONSTRAINT revisions_record_type_check,
         ADD CONSTRAINT revisions_record_type_check CHECK (record_type IN ('park', 'manufacturer', 'ride'))",
        "ALTER TABLE changes DROP CONSTRAINT changes_record_type_check,
         ADD CONSTRAINT changes_record_type_check CHECK (record_type IN ('park', 'manufacturer', 'ride'))",
    ] {
        tx.query(statement).statement().await?;
    }

    // See ADR 0020.
    tx.query(
        "DO $$ BEGIN
            IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
                GRANT SELECT ON rides, ride_name_histories, ride_status_histories TO padb_read;
            END IF;
        END $$",
    )
    .statement()
    .await?;
    Ok(())
}
