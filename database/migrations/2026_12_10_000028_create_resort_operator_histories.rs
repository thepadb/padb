use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0012 and ADR 0024.
    tx.schema()
        .create("resort_operator_histories", |table| {
            table.id();
            table
                .foreign_uuid("resort_id")
                .references("resorts")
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
            table.unique(["resort_id", "position"]);
            table.index(["operator_id"]);
            table.check(
                "resort_operator_histories_position_not_negative",
                col("position").ge(0),
            );
        })
        .await?;
    for statement in [
        "ALTER TABLE resort_operator_histories ADD CONSTRAINT resort_operator_histories_took_over_both_or_neither
         CHECK ((took_over_date IS NULL) = (took_over_precision IS NULL))",
        "ALTER TABLE resort_operator_histories ADD CONSTRAINT resort_operator_histories_took_over_canonical
         CHECK (took_over_precision IS NULL OR took_over_precision = 'day'
         OR (took_over_precision = 'month' AND EXTRACT(DAY FROM took_over_date) = 1)
         OR (took_over_precision = 'year' AND EXTRACT(MONTH FROM took_over_date) = 1 AND EXTRACT(DAY FROM took_over_date) = 1))",
    ] {
        tx.query(statement).statement().await?;
    }

    // See ADR 0020.
    tx.query(
        "DO $$ BEGIN
            IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
                GRANT SELECT ON resort_operator_histories TO padb_read;
            END IF;
        END $$",
    )
    .statement()
    .await?;
    Ok(())
}
