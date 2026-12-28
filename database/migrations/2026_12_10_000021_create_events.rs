use laravel::db::sqlx::AssertSqlSafe;
use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0012 and ADR 0024.
    tx.schema()
        .create("events", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("park_id").references("parks");
            table.text("name");
            table.enumeration(
                "season",
                [
                    "halloween",
                    "christmas",
                    "easter",
                    "spring",
                    "summer",
                    "autumn",
                    "winter",
                ],
            );
            table.big_integer("version").default(0);
            table.timestamp("created_at");
            table.timestamp("updated_at");
            table.index(["park_id"]);
        })
        .await?;
    tx.schema()
        .create("event_names", |table| {
            table.id();
            table
                .foreign_uuid("event_id")
                .references("events")
                .cascade_on_delete();
            table.integer("position");
            table.text("name");
            table.date("first_used_date").nullable();
            table
                .enumeration("first_used_precision", ["year", "month", "day"])
                .nullable();
            table.unique(["event_id", "position"]);
            table.check("event_names_position_not_negative", col("position").ge(0));
        })
        .await?;
    for statement in [
        "ALTER TABLE events ADD CONSTRAINT events_name_not_blank CHECK (name ~ '\\S')",
        "ALTER TABLE event_names ADD CONSTRAINT event_names_name_not_blank CHECK (name ~ '\\S')",
        "ALTER TABLE event_names ADD CONSTRAINT event_names_first_used_both_or_neither
         CHECK ((first_used_date IS NULL) = (first_used_precision IS NULL))",
        "ALTER TABLE event_names ADD CONSTRAINT event_names_first_used_canonical
         CHECK (first_used_precision IS NULL OR first_used_precision = 'day'
         OR (first_used_precision = 'month' AND EXTRACT(DAY FROM first_used_date) = 1)
         OR (first_used_precision = 'year' AND EXTRACT(MONTH FROM first_used_date) = 1 AND EXTRACT(DAY FROM first_used_date) = 1))",
    ] {
        tx.query(AssertSqlSafe(statement)).statement().await?;
    }
    for table in ["revisions", "changes"] {
        tx.query(AssertSqlSafe(format!(
            "ALTER TABLE {table} DROP CONSTRAINT {table}_record_type_check,
             ADD CONSTRAINT {table}_record_type_check CHECK (record_type IN (
                'park', 'manufacturer', 'ride', 'ride_model', 'operator', 'show', 'meet_and_greet', 'walk_through', 'restaurant', 'shop', 'event'
             ))"
        ))).statement().await?;
    }

    // See ADR 0020.
    tx.query(AssertSqlSafe(
        "DO $$ BEGIN
            IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
                GRANT SELECT ON events, event_names TO padb_read;
            END IF;
        END $$",
    ))
    .statement()
    .await?;
    Ok(())
}
