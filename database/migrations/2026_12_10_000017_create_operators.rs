use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0012 and ADR 0024.
    tx.schema()
        .create("operators", |table| {
            table.uuid("id").primary();
            table.text("name");
            table.text("country").nullable();
            table.big_integer("version").default(0);
            table.timestamp("created_at");
            table.timestamp("updated_at");
        })
        .await?;
    tx.schema()
        .create("operator_name_histories", |table| {
            table.id();
            table
                .foreign_uuid("operator_id")
                .references("operators")
                .cascade_on_delete();
            table.integer("position");
            table.text("name");
            table.date("first_used_date").nullable();
            table
                .enumeration("first_used_precision", ["year", "month", "day"])
                .nullable();
            table.unique(["operator_id", "position"]);
            table.check(
                "operator_name_histories_position_not_negative",
                col("position").ge(0),
            );
        })
        .await?;
    tx.schema()
        .create("park_operator_histories", |table| {
            table.id();
            table
                .foreign_uuid("park_id")
                .references("parks")
                .cascade_on_delete();
            table.integer("position");
            table
                .foreign_uuid("operator_id")
                .references("operators")
                .restrict_on_delete();
            table.date("took_over_date").nullable();
            table
                .enumeration("took_over_precision", ["year", "month", "day"])
                .nullable();
            table.unique(["park_id", "position"]);
            table.index(["operator_id"]);
            table.check(
                "park_operator_histories_position_not_negative",
                col("position").ge(0),
            );
        })
        .await?;
    for statement in [
        "ALTER TABLE operators ADD CONSTRAINT operators_name_not_blank CHECK (name ~ '\\S')",
        "ALTER TABLE operators ADD CONSTRAINT operators_country_is_alpha_2 CHECK (country ~ '^[A-Z]{2}$')",
        "ALTER TABLE operator_name_histories ADD CONSTRAINT operator_name_histories_name_not_blank CHECK (name ~ '\\S')",
        "ALTER TABLE operator_name_histories ADD CONSTRAINT operator_name_histories_first_used_both_or_neither
         CHECK ((first_used_date IS NULL) = (first_used_precision IS NULL))",
        "ALTER TABLE operator_name_histories ADD CONSTRAINT operator_name_histories_first_used_canonical
         CHECK (first_used_precision IS NULL OR first_used_precision = 'day'
         OR (first_used_precision = 'month' AND EXTRACT(DAY FROM first_used_date) = 1)
         OR (first_used_precision = 'year' AND EXTRACT(MONTH FROM first_used_date) = 1 AND EXTRACT(DAY FROM first_used_date) = 1))",
        "ALTER TABLE park_operator_histories ADD CONSTRAINT park_operator_histories_took_over_both_or_neither
         CHECK ((took_over_date IS NULL) = (took_over_precision IS NULL))",
        "ALTER TABLE park_operator_histories ADD CONSTRAINT park_operator_histories_took_over_canonical
         CHECK (took_over_precision IS NULL OR took_over_precision = 'day'
         OR (took_over_precision = 'month' AND EXTRACT(DAY FROM took_over_date) = 1)
         OR (took_over_precision = 'year' AND EXTRACT(MONTH FROM took_over_date) = 1 AND EXTRACT(DAY FROM took_over_date) = 1))",
        "ALTER TABLE revisions DROP CONSTRAINT revisions_record_type_check,
         ADD CONSTRAINT revisions_record_type_check CHECK (record_type IN ('park', 'manufacturer', 'ride', 'ride_model', 'operator'))",
        "ALTER TABLE changes DROP CONSTRAINT changes_record_type_check,
         ADD CONSTRAINT changes_record_type_check CHECK (record_type IN ('park', 'manufacturer', 'ride', 'ride_model', 'operator'))",
    ] {
        tx.query(statement).statement().await?;
    }

    // See ADR 0020.
    tx.query(
        "DO $$ BEGIN
            IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
                GRANT SELECT ON operators, operator_name_histories, park_operator_histories TO padb_read;
            END IF;
        END $$",
    )
    .statement()
    .await?;
    Ok(())
}
