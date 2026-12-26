use laravel::db::AnyTransaction;
use laravel::db::sqlx::AssertSqlSafe;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // See ADR 0007.
    for table in ["restaurants", "shops"] {
        tx.query(AssertSqlSafe(format!(
            "ALTER TABLE {table}
             ALTER COLUMN park_id DROP NOT NULL,
             ADD COLUMN hotel_id UUID REFERENCES hotels(id),
             ADD COLUMN district_id UUID REFERENCES districts(id),
             ADD CONSTRAINT {table}_exactly_one_owner CHECK (num_nonnulls(park_id, hotel_id, district_id) = 1),
             ADD CONSTRAINT {table}_area_requires_park CHECK (area_id IS NULL OR park_id IS NOT NULL)"
        )))
        .statement()
        .await?;
        for owner in ["hotel", "district"] {
            tx.query(AssertSqlSafe(format!(
                "CREATE INDEX {table}_{owner}_id_id_idx ON {table} ({owner}_id, id)"
            )))
            .statement()
            .await?;
        }
    }
    Ok(())
}
