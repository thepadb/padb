// PROTOTYPE: a PADB-shaped subset to prove the schema builder copes.
use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("contributors", |table| {
            table.uuid("id").primary();
            table.foreign_id("user_id").unique().references("users").cascade_on_delete();
            table.string("username").unique();
            table.enumeration("role", ["contributor", "trusted_contributor", "moderator", "admin"]);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("parks", |table| {
            table.uuid("id").primary();
            table.text("name");
            table.char("country").length(2).index();
            table.timestamps();
        })
        .await?;
    // Regex and btrim aren't in the condition API, so raw SQL.
    tx.query("ALTER TABLE parks ADD CONSTRAINT parks_name_not_blank CHECK (btrim(name) <> '')")
        .statement()
        .await?;
    tx.query("ALTER TABLE parks ADD CONSTRAINT parks_country_is_alpha_2 CHECK (country ~ '^[A-Z]{2}$')")
        .statement()
        .await?;

    tx.schema()
        .create("park_names", |table| {
            table.id();
            table.foreign_uuid("park_id").references("parks").cascade_on_delete();
            table.integer("position");
            table.text("name");
            table.date("first_used_on").nullable();
            table.enumeration("first_used_precision", ["year", "month", "day"]).nullable();
            table.unique(["park_id", "position"]);
            table.check("park_names_position_not_negative", col("position").ge(0));
        })
        .await?;

    tx.schema()
        .create("revisions", |table| {
            table.uuid("id").primary();
            table.enumeration("record_type", ["park"]);
            table.uuid("record_id");
            table.foreign_uuid("contributor_id").references("contributors");
            table.integer("schema_version");
            table.jsonb("changes");
            table.foreign_uuid("accepted_by").nullable().references("contributors");
            table.timestamp("accepted_at").nullable();
            table.jsonb("superseded_fields").default(serde_json::json!([]));
            table.timestamps();
            table.index(["record_type", "record_id", "created_at"]);
        })
        .await?;
    tx.query("ALTER TABLE revisions ADD CONSTRAINT revisions_changes_is_object CHECK (jsonb_typeof(changes) = 'object')")
        .statement()
        .await?;
    Ok(())
}
