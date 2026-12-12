use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0008, ADR 0009, ADR 0024.
    tx.schema()
        .create("parks", |table| {
            table.uuid("id").primary();
            table.text("name");
            table.char("country").length(2);
            table.timestamp("created_at");
            table.timestamp("updated_at");
            table.index(["country", "id"]);
        })
        .await?;
    tx.query("ALTER TABLE parks ADD CONSTRAINT parks_name_not_blank CHECK (name ~ '\\S')")
        .statement()
        .await?;
    tx.query(
        "ALTER TABLE parks ADD CONSTRAINT parks_country_is_alpha_2 CHECK (country ~ '^[A-Z]{2}$')",
    )
    .statement()
    .await?;

    tx.schema()
        .create("areas", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("park_id")
                .index()
                .references("parks")
                .cascade_on_delete();
            table.text("name");
        })
        .await?;
    tx.query("ALTER TABLE areas ADD CONSTRAINT areas_name_not_blank CHECK (name ~ '\\S')")
        .statement()
        .await?;

    // See ADR 0010, ADR 0024.
    tx.schema()
        .create("park_status_histories", |table| {
            table.id();
            table
                .foreign_uuid("park_id")
                .references("parks")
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
            table.unique(["park_id", "position"]);
            table.check(
                "park_status_histories_position_not_negative",
                col("position").ge(0),
            );
        })
        .await?;
    tx.query(
        "ALTER TABLE park_status_histories ADD CONSTRAINT park_status_histories_began_both_or_neither \
         CHECK ((began_date IS NULL) = (began_precision IS NULL))",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE park_status_histories ADD CONSTRAINT park_status_histories_began_canonical \
         CHECK (began_precision IS NULL OR began_precision = 'day' \
         OR (began_precision = 'month' AND EXTRACT(DAY FROM began_date) = 1) \
         OR (began_precision = 'year' AND EXTRACT(MONTH FROM began_date) = 1 AND EXTRACT(DAY FROM began_date) = 1))",
    )
    .statement()
    .await?;

    // See ADR 0010, ADR 0018, ADR 0024.
    tx.schema()
        .create("park_name_histories", |table| {
            table.id();
            table
                .foreign_uuid("park_id")
                .references("parks")
                .cascade_on_delete();
            table.integer("position");
            table.text("name");
            table.date("first_used_date").nullable();
            table
                .enumeration("first_used_precision", ["year", "month", "day"])
                .nullable();
            table.unique(["park_id", "position"]);
            table.check(
                "park_name_histories_position_not_negative",
                col("position").ge(0),
            );
        })
        .await?;
    tx.query(
        "ALTER TABLE park_name_histories ADD CONSTRAINT park_name_histories_name_not_blank \
         CHECK (name ~ '\\S')",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE park_name_histories ADD CONSTRAINT park_name_histories_first_used_both_or_neither \
         CHECK ((first_used_date IS NULL) = (first_used_precision IS NULL))",
    )
    .statement()
    .await?;
    tx.query(
        "ALTER TABLE park_name_histories ADD CONSTRAINT park_name_histories_first_used_canonical \
         CHECK (first_used_precision IS NULL OR first_used_precision = 'day' \
         OR (first_used_precision = 'month' AND EXTRACT(DAY FROM first_used_date) = 1) \
         OR (first_used_precision = 'year' AND EXTRACT(MONTH FROM first_used_date) = 1 AND EXTRACT(DAY FROM first_used_date) = 1))",
    )
    .statement()
    .await?;

    // See ADR 0020.
    tx.query(
        "DO $$ BEGIN
            IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
                GRANT SELECT ON parks, areas, park_status_histories, park_name_histories TO padb_read;
            END IF;
        END $$",
    )
    .statement()
    .await?;

    Ok(())
}
