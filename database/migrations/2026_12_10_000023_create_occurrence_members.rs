use laravel::db::AnyTransaction;
use laravel::db::sqlx::AssertSqlSafe;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    const MEMBERS: [(&str, &str); 6] = [
        ("ride_id", "rides"),
        ("show_id", "shows"),
        ("meet_and_greet_id", "meet_and_greets"),
        ("walk_through_id", "walk_throughs"),
        ("restaurant_id", "restaurants"),
        ("shop_id", "shops"),
    ];
    // See ADR 0012 and ADR 0024.
    tx.schema()
        .create("occurrence_members", |table| {
            table.id();
            table
                .foreign_uuid("occurrence_id")
                .references("occurrences")
                .cascade_on_delete();
            for (column, records) in MEMBERS {
                table.uuid(column).nullable();
                table.index([column]);
                table.unique(["occurrence_id", column]);
                table.foreign([column]).references(records, ["id"]);
            }
        })
        .await?;
    let columns = MEMBERS.map(|(column, _)| column).join(", ");
    tx.query(AssertSqlSafe(format!(
        "ALTER TABLE occurrence_members ADD CONSTRAINT occurrence_members_exactly_one
         CHECK (num_nonnulls({columns}) = 1)"
    )))
    .statement()
    .await?;

    // See ADR 0020.
    tx.query(AssertSqlSafe(
        "DO $$ BEGIN
            IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'padb_read') THEN
                GRANT SELECT ON occurrence_members TO padb_read;
            END IF;
        END $$",
    ))
    .statement()
    .await?;
    Ok(())
}
