# Eloquent models for every read and write

The app reaches the database through Laravel Rust's models and query builder (Laravel's Eloquent) wherever they can express the query, saves included, and builds its schema with schema-builder migrations in `database/migrations/`. Tables are named the Laravel way, plural (`parks`, `park_names`, `revisions`), each with a model in `src/models/`. Raw SQL outside a migration is reserved for operations the builder cannot express, such as `FOR NO KEY UPDATE`, advisory locks and PostgreSQL JSON functions. Each such site carries a `// See ADR 0024` comment.

Each record type has one save function, which locks the record's current row, writes the Revision and applies the change in one transaction, all or nothing (ADR 0012, ADR 0016):

```rust
// See ADR 0024: the shape of a save
db::transaction(async move |_| {
    let park = Park::query().filter(Park::id.eq(park_id)).lock_for_update().first().await?.or_abort(404)?;
    let revision = create!(Revision { record_type: RecordType::Park, record_id: park.id, changes, .. }).await?;
    update!(park { name }).await?;
    Ok(revision)
})
.await
```

Pages, the API and console commands all save through these functions, never by writing tables directly.

Where Laravel lacks a feature, the app does it the Laravel way rather than reaching around the models (ADR 0022):

* **Enums:** text columns with a CHECK, from the schema builder's `enumeration(..)`, read into Rust enums with `#[derive(Enum)]`. No native Postgres enums.
* **Multi-column keys:** a model has one key, so history tables have an `id` key and a unique index, e.g. on `(park_id, position)`.
* **Conditional updates,** such as Onboarding, which must refuse a user already onboarded (ADR 0013, ADR 0021): one update whose `where` matches only a row in the right state, refused when it changes no row. Never read, check, then write without a lock, and never `first_or_create` where a second must be refused, since it quietly returns the existing row.
* **List columns** such as `superseded_fields`: JSON (`Json<Vec<String>>`).
* **CHECKs the builder can't express** (`btrim`, regular expressions, `jsonb_typeof`), generated columns and grants: raw SQL in the migration, e.g. `tx.query("ALTER TABLE parks ADD CONSTRAINT ...").statement()`.

Models are checked against the model struct, not the database, so one test, the schema test, compares every model's table, columns and nullability with the migrated database, and fails on a field the database lacks. Model metadata has no column types yet, so a type mismatch surfaces only when the query runs.

We chose models throughout over raw, compile-checked SQL beside them because two ways to the data would mean two sets of conventions, and every place the models fall short is something to improve upstream rather than route around. The cost is that queries are no longer checked against the database when the app compiles; the schema test catches names and nullability, not types.
