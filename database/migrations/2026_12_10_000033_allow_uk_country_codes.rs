use laravel::db::AnyTransaction;

// See ADR 0028. Only widens, so the previous release still runs against it (ADR 0017).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for sql in [
        "ALTER TABLE parks
             ALTER COLUMN country TYPE text,
             DROP CONSTRAINT parks_country_is_alpha_2,
             ADD CONSTRAINT parks_country_is_code CHECK (country ~ '^[A-Z]{2}(-[A-Z]{3})?$')",
        "ALTER TABLE resorts
             ALTER COLUMN country TYPE text,
             DROP CONSTRAINT resorts_country_is_alpha_2,
             ADD CONSTRAINT resorts_country_is_code CHECK (country ~ '^[A-Z]{2}(-[A-Z]{3})?$')",
        "ALTER TABLE manufacturers
             DROP CONSTRAINT manufacturers_country_is_alpha_2,
             ADD CONSTRAINT manufacturers_country_is_code CHECK (country ~ '^[A-Z]{2}(-[A-Z]{3})?$')",
        "ALTER TABLE operators
             DROP CONSTRAINT operators_country_is_alpha_2,
             ADD CONSTRAINT operators_country_is_code CHECK (country ~ '^[A-Z]{2}(-[A-Z]{3})?$')",
    ] {
        tx.query(sql).statement().await?;
    }
    Ok(())
}
