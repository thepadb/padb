use laravel::db::{AnyTransaction, col};
use laravel::db::sqlx::AssertSqlSafe;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0005, ADR 0012 and ADR 0024.
    create_tables(tx, "meet_and_greets", "meet_and_greet_id", "meet_and_greet_name_histories", "meet_and_greet_status_histories").await?;
    create_tables(tx, "walk_throughs", "walk_through_id", "walk_through_name_histories", "walk_through_status_histories").await?;

    for table in ["revisions", "changes"] {
        tx.query(AssertSqlSafe(format!(
            "ALTER TABLE {table} DROP CONSTRAINT {table}_record_type_check,
             ADD CONSTRAINT {table}_record_type_check CHECK (record_type IN (
                'park', 'manufacturer', 'ride', 'ride_model', 'operator', 'show', 'meet_and_greet', 'walk_through'
             ))"
        ))).statement().await?;
    }
    Ok(())
}

async fn create_tables(
    tx: &mut AnyTransaction<'_>,
    records: &str,
    owner: &str,
    names: &str,
    statuses: &str,
) -> laravel::Result<()> {
    tx.schema()
        .create(records, |table| {
            table.uuid("id").primary();
            table.foreign_uuid("park_id").references("parks");
            table.uuid("area_id").nullable();
            table.text("name");
            table.big_integer("version").default(0);
            table.timestamp("created_at");
            table.timestamp("updated_at");
            table.index(["park_id"]);
            table.index(["area_id"]);
        })
        .await?;
    tx.schema()
        .create(names, |table| {
            table.id();
            table
                .foreign_uuid(owner)
                .references(records)
                .cascade_on_delete();
            table.integer("position");
            table.text("name");
            table.date("first_used_date").nullable();
            table
                .enumeration("first_used_precision", ["year", "month", "day"])
                .nullable();
            table.unique([owner, "position"]);
            table.check(
                format!("{names}_position_not_negative"),
                col("position").ge(0),
            );
        })
        .await?;
    tx.schema()
        .create(statuses, |table| {
            table.id();
            table
                .foreign_uuid(owner)
                .references(records)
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
            table.unique([owner, "position"]);
            table.check(
                format!("{statuses}_position_not_negative"),
                col("position").ge(0),
            );
        })
        .await?;
    for statement in [
        format!("ALTER TABLE {records} ADD CONSTRAINT {records}_area_id_fkey FOREIGN KEY (area_id) REFERENCES areas(id)"),
        format!("ALTER TABLE {records} ADD CONSTRAINT {records}_name_not_blank CHECK (name ~ '\\S')"),
        format!("ALTER TABLE {names} ADD CONSTRAINT {names}_name_not_blank CHECK (name ~ '\\S')"),
        format!("ALTER TABLE {names} ADD CONSTRAINT {names}_first_used_both_or_neither
         CHECK ((first_used_date IS NULL) = (first_used_precision IS NULL))"),
        format!("ALTER TABLE {names} ADD CONSTRAINT {names}_first_used_canonical
         CHECK (first_used_precision IS NULL OR first_used_precision = 'day'
         OR (first_used_precision = 'month' AND EXTRACT(DAY FROM first_used_date) = 1)
         OR (first_used_precision = 'year' AND EXTRACT(MONTH FROM first_used_date) = 1 AND EXTRACT(DAY FROM first_used_date) = 1))"),
        format!("ALTER TABLE {statuses} ADD CONSTRAINT {statuses}_began_both_or_neither
         CHECK ((began_date IS NULL) = (began_precision IS NULL))"),
        format!("ALTER TABLE {statuses} ADD CONSTRAINT {statuses}_began_canonical
         CHECK (began_precision IS NULL OR began_precision = 'day'
         OR (began_precision = 'month' AND EXTRACT(DAY FROM began_date) = 1)
         OR (began_precision = 'year' AND EXTRACT(MONTH FROM began_date) = 1 AND EXTRACT(DAY FROM began_date) = 1))"),
    ] {
        tx.query(AssertSqlSafe(statement)).statement().await?;
    }

    // See ADR 0020.
    tx.query(AssertSqlSafe(format!(
        "DO $$ BEGIN
            IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
                GRANT SELECT ON {records}, {names}, {statuses} TO padb_read;
            END IF;
        END $$",
    )))
    .statement()
    .await?;
    Ok(())
}
