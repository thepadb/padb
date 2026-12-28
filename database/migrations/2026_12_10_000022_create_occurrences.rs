use laravel::db::sqlx::AssertSqlSafe;
use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0008, ADR 0012 and ADR 0024.
    tx.schema()
        .create("occurrences", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("event_id")
                .references("events")
                .cascade_on_delete();
            table.integer("position");
            // See ADR 0010.
            table.date("start_date");
            table.enumeration("start_precision", ["year", "month", "day"]);
            table.date("end_date").nullable();
            table
                .enumeration("end_precision", ["year", "month", "day"])
                .nullable();
            table.check("occurrences_position_not_negative", col("position").ge(0));
        })
        .await?;
    for statement in [
        // Deferred, so entries can trade positions within a save
        "ALTER TABLE occurrences ADD CONSTRAINT occurrences_event_id_position_unique
         UNIQUE (event_id, position) DEFERRABLE INITIALLY DEFERRED",
        "ALTER TABLE occurrences ADD CONSTRAINT occurrences_start_canonical
         CHECK (start_precision = 'day'
         OR (start_precision = 'month' AND EXTRACT(DAY FROM start_date) = 1)
         OR (start_precision = 'year' AND EXTRACT(MONTH FROM start_date) = 1 AND EXTRACT(DAY FROM start_date) = 1))",
        "ALTER TABLE occurrences ADD CONSTRAINT occurrences_end_both_or_neither
         CHECK ((end_date IS NULL) = (end_precision IS NULL))",
        "ALTER TABLE occurrences ADD CONSTRAINT occurrences_end_canonical
         CHECK (end_precision IS NULL OR end_precision = 'day'
         OR (end_precision = 'month' AND EXTRACT(DAY FROM end_date) = 1)
         OR (end_precision = 'year' AND EXTRACT(MONTH FROM end_date) = 1 AND EXTRACT(DAY FROM end_date) = 1))",
    ] {
        tx.query(AssertSqlSafe(statement)).statement().await?;
    }

    // See ADR 0020.
    tx.query(AssertSqlSafe(
        "DO $$ BEGIN
            IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
                GRANT SELECT ON occurrences TO padb_read;
            END IF;
        END $$",
    ))
    .statement()
    .await?;
    Ok(())
}
