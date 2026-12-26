use laravel::db::sqlx::AssertSqlSafe;
use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0007, ADR 0008, ADR 0024.
    tx.schema()
        .create("districts", |table| {
            table.uuid("id").primary();
            table.text("name");
            table.foreign_uuid("resort_id").references("resorts");
            table.big_integer("version").default(0);
            table.timestamp("created_at");
            table.timestamp("updated_at");
            table.index(["resort_id", "id"]);
        })
        .await?;
    tx.query("ALTER TABLE districts ADD CONSTRAINT districts_name_not_blank CHECK (name ~ '\\S')")
        .statement()
        .await?;

    // See ADR 0010, ADR 0024.
    tx.schema()
        .create("district_status_histories", |table| {
            table.id();
            table
                .foreign_uuid("district_id")
                .references("districts")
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
            table.unique(["district_id", "position"]);
            table.check(
                "district_status_histories_position_not_negative",
                col("position").ge(0),
            );
        })
        .await?;
    tx.query(
        "ALTER TABLE district_status_histories ADD CONSTRAINT district_status_histories_began_both_or_neither \
         CHECK ((began_date IS NULL) = (began_precision IS NULL))",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE district_status_histories ADD CONSTRAINT district_status_histories_began_canonical \
         CHECK (began_precision IS NULL OR began_precision = 'day' \
         OR (began_precision = 'month' AND EXTRACT(DAY FROM began_date) = 1) \
         OR (began_precision = 'year' AND EXTRACT(MONTH FROM began_date) = 1 AND EXTRACT(DAY FROM began_date) = 1))",
    )
    .statement()
    .await?;

    // See ADR 0010, ADR 0018, ADR 0024.
    tx.schema()
        .create("district_name_histories", |table| {
            table.id();
            table
                .foreign_uuid("district_id")
                .references("districts")
                .cascade_on_delete();
            table.integer("position");
            table.text("name");
            table.date("first_used_date").nullable();
            table
                .enumeration("first_used_precision", ["year", "month", "day"])
                .nullable();
            table.unique(["district_id", "position"]);
            table.check(
                "district_name_histories_position_not_negative",
                col("position").ge(0),
            );
        })
        .await?;
    tx.query(
        "ALTER TABLE district_name_histories ADD CONSTRAINT district_name_histories_name_not_blank \
         CHECK (name ~ '\\S')",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE district_name_histories ADD CONSTRAINT district_name_histories_first_used_both_or_neither \
         CHECK ((first_used_date IS NULL) = (first_used_precision IS NULL))",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE district_name_histories ADD CONSTRAINT district_name_histories_first_used_canonical \
         CHECK (first_used_precision IS NULL OR first_used_precision = 'day' \
         OR (first_used_precision = 'month' AND EXTRACT(DAY FROM first_used_date) = 1) \
         OR (first_used_precision = 'year' AND EXTRACT(MONTH FROM first_used_date) = 1 AND EXTRACT(DAY FROM first_used_date) = 1))",
    )
    .statement()
    .await?;

    for table in ["revisions", "changes"] {
        tx.query(AssertSqlSafe(format!(
            "ALTER TABLE {table} DROP CONSTRAINT {table}_record_type_check,
             ADD CONSTRAINT {table}_record_type_check CHECK (record_type IN (
                'park', 'resort', 'hotel', 'district', 'manufacturer', 'ride', 'ride_model', 'operator', 'show',
                'meet_and_greet', 'walk_through', 'restaurant', 'shop', 'event'
             ))"
        )))
        .statement()
        .await?;
    }

    // See ADR 0020.
    tx.query(
        "DO $$ BEGIN
            IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
                GRANT SELECT ON districts, district_status_histories, district_name_histories TO padb_read;
            END IF;
        END $$",
    )
    .statement()
    .await?;

    Ok(())
}
