# Laravel Rust 0.2.0 ORM fit for PADB's hard cases

Read-only research, 4 December 2026. Source only (nothing built or run), so "YES" means the API is documented and present, not that it was exercised. Follows [laravel-rust-0.2-recheck.md](laravel-rust-0.2-recheck.md).

Paths: `DB/` = `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/laravel-rust-database-0.2.0/src/`; `DOCS/` = `.../laravel-rust-0.2.0/docs/`; `MM/` = `.../laravel-rust-model-macros-0.2.0/src/`.

## Verdict table

| # | Case | Verdict | Short reason |
|---|---|---|---|
| 1 | Transactions and row locking | YES | `db::transaction`, ambient joining, savepoints, `lock_for_update` on model queries |
| 2 | Model hooks and events to write a Revision | PARTIAL | Hooks and events exist, but are the wrong shape for ADR 0012 Revisions |
| 3 | JSON/JSONB casts | YES | `db::Json` derive, `Json<T>`, `serde_json::Value`; `jsonb` in schema builder |
| 4 | UUID v7 keys | YES | `Uuid` key is generated as v7 on create |
| 5 | Postgres native enums | NO (check-constraint text enums: YES) | `Enum` derive binds as text; no `CREATE TYPE` |
| 6 | PostGIS and raw expressions | PARTIAL | Raw expressions YES; spatial columns only in the schema builder, no spatial model type |
| 7 | Relationships | YES | `belongs_to`, `has_many`, `has_one`, eager `with` |
| 8 | Composite primary keys | NO | Macro rejects more than one `#[key]` |
| 9 | Partial dates (nullable ints) | YES | `Option<i16/i32>` columns |
| 10 | Upserts and keyset pagination | PARTIAL | Plain upsert YES; conditional `ON CONFLICT ... WHERE` and `RETURNING` NO; cursor is opaque, not a bare id |
| 11 | Raw SQL / sqlx in the same transaction | YES | Ambient transaction, `db::query!(tx, ..)`, `tx.native()` |

Overall: the ORM covers the simple reads and writes. PADB's hardest SQL stays raw, and loses `sqlx::query!` compile checking (see "Raw SQL loses compile checking" below).

## 1. Transactions and row locking: YES

* `db::transaction(async |tx| { .. })` commits on `Ok`, rolls back on `Err`: `DB/db.rs:977`; `Connection::transaction` at `DB/db/connection.rs:346`.
* Retry on deadlock or serialization failure (`40001`, `40P01`): `transaction_with_attempts`, `DB/db.rs:1018`, `DB/db/connection.rs:396`.
* Nested `transaction` gives a savepoint: `DOCS/database.md:771`; manual `begin`/`commit`/`rollback`: `DOCS/database.md:833-858`.
* Every query inside the closure, including model queries and creates not passed `tx`, joins the transaction: `DOCS/database.md:769`. So several model writes in one `db::transaction` are atomic. `db::default_connection()?.outside_transaction()` escapes it: `DOCS/database.md:776`.
* Row locking: `Builder::lock_for_update()` (`DB/db/builder.rs:620`, `FOR UPDATE`), `shared_lock()` (`:626`), `skip_locked()` (`:645`), `no_wait()` (`:655`). `impl<M> Builder<M>` (`DB/db/builder.rs:345`) means model queries get these (`Model::query().filter(..).lock_for_update().first()`; the crate itself calls `query.shared_lock().first()` on a model query at `DB/model/write.rs:712`). Locking reads go to the writer. Docs: `DOCS/queries.md:930-957`.
* PADB fit: `lock_park` (`apps/api/src/parks.rs:610`, `SELECT ... FROM park WHERE id = $1 FOR UPDATE`) maps directly to `Park::query().filter(Park::id.eq(id)).lock_for_update().first()`.

## 2. Model events and observers: PARTIAL

What exists:

* `Hooks` trait (opt in with `#[model(hooks)]`): `creating(&mut Draft<Self>)`, `updating(&mut self, &Changes<Self>)`, `deleting(&self)`; all run before the write and an `Err` aborts it: `DB/model/lifecycle.rs:70`, `:83`, and the module docs at `:1-60`.
* `Changes` exposes old and new values per column and an `iter()` of `Change { column, old, new }`, "such as to record them in an audit log": `DB/model/lifecycle.rs:301-308` (struct at `:~170`).
* After-write events `Created<M>`, `Updated<M>`, `Deleted<M>` (`DB/model/lifecycle.rs:376,386,396`) handled by `#[listener]` functions: `DOCS/models.md:1579-1600`. Inside a transaction listeners are deferred to commit and dropped on rollback; `#[listener(at_dispatch)]` runs them inside the transaction so their writes roll back together: `DOCS/models.md:1600`, `DOCS/events.md:374-398`.
* Because the transaction is ambient (item 1), a `Hooks::updating` or an `at_dispatch` listener that does `create!(Revision { .. })` joins the caller's transaction.

Why only PARTIAL for PADB:

* Hooks and events fire only for single-model writes. `insert`, `upsert`, `update`, `delete` on a query, and `update_values` run none: `DOCS/models.md:1189`, `:1652-1660`; `DB/model/lifecycle.rs` docs at `:50-53`. Any bulk path silently skips the Revision.
* Hooks receive only the model's own columns. A PADB Revision's `changes` jsonb also spans `park_name_history`, `park_status_history` and `area` (`work_out_changes`, `ParkChanges`), which no single model's hook sees.
* A Pending Revision (ADR 0013, `record_pending` in `apps/api/src/parks.rs`) writes a `revision` row and does NOT write the Park. There is no model write to hook. The Revision is a first-class action, not a side effect of a save.
* Hooks cannot see the acting Contributor, which a Revision needs (`contributor_id`); it would have to come from ambient request context.
* `Change` rows must be written in the same transaction; `at_dispatch` listeners do that, but ordering hazards (Revision written before or after the apply) are hand-managed.

Recommendation: keep an explicit `save_changes`-style service function in a `db::transaction`. Use hooks only for invariants, not Revision logging.

## 3. JSON/JSONB columns: YES

* Derive `db::Json` on a Serde struct; binds and reads back as JSON: `DOCS/database.md:464-496`, `DOCS/models.md` "JSON columns" (`#:236`).
* Model columns can be `serde_json::Value`, `Json<T>`, `Map`, or `Vec<T: JsonElement>`, with `.path(..)`, `.json_contains(..)`, `.json_length()`: `DB/model/column.rs:492-524`; binding as `Value::Json`: `DB/db/neutral/value.rs:78,92-97`.
* Schema builder has `json()` and `jsonb()`: `DOCS/database.md:490` (mention), `DOCS/schema.md` column types. PostgreSQL stores it in a native JSON column: `DOCS/database.md:496`.
* PADB fit: `revision.changes jsonb` with `ParkChanges` deriving `db::Json` replaces `sqlx::types::Json` (`apps/api/src/parks.rs:12`). The `CHECK (jsonb_typeof(changes) = 'object')` is DB-side and unaffected.
* Unconfirmed: whether the bind is `json` or `jsonb` type on Postgres (implicit cast is normally fine).

## 4. UUID v7 keys: YES

* `impl ModelKey for uuid::Uuid` returns `KeySource::Generated(crate::str::uuid7())`, so `create` generates a v7 UUID when the key is unset: `DB/model/mod.rs:309-316`. Docs: `DOCS/models.md` primary keys table (`:147`).
* The key trait also accepts a `Newtype` over `Uuid` if it implements `Eq`, `Hash`, `Display`, `Deserialize`: `DB/model/mod.rs:262-266`. `ParkId(Uuid)` fits but needs those impls (it has them).
* `AGGREGATES = false` for `Uuid`: `has_one(latest_of_many)` ranks rows instead of using `max` (Postgres has no `max(uuid)`): `DB/model/mod.rs:279-283`. Fine, slower for that one relation type.
* `Value::Uuid` binds natively on Postgres: `DB/db/neutral/value.rs:79-80`. Schema `uuid()` column: `DB/db/schema/blueprint.rs:358-360`.
* PADB currently sets the id in Rust before inserting (`Uuid::now_v7()`, `apps/api/src/parks.rs:350`, ADR 0008) so a Pending creation holds the id it gets once Accepted. A model `create` with the key set explicitly also works; generation is only used when unset.
* Migrations use `DEFAULT uuidv7()` (Postgres 18); a model that leaves the key unset generates in Rust instead, so the DB default becomes a fallback only.

## 5. Postgres native enums: NO (text + CHECK: YES)

* `#[derive(Enum)]` stores the Serde name "in a text column": `DOCS/models.md` "Enum columns" (`:212-235`), `DOCS/database.md:497-520`; implementation binds as `Value::Text` (`DB/db/neutral/value.rs:103-107`).
* No `CREATE TYPE ... AS ENUM` in the schema builder: `enumeration` is text with allowed values (`DOCS/schema.md:143`). Schema inspection reads pg enum types for dumps only: `DB/db/schema/inspect.rs:126`.
* PADB uses a native enum: `CREATE TYPE record_type AS ENUM ('park')` (`apps/api/migrations/20261121000002_park.sql`), used by `revision.record_type` and `change.record_type`. Binding text to a Postgres enum column fails (`operator does not exist` or `column is of type record_type but expression is of type text`) unless the SQL casts (`$1::record_type`). Not exercised.
* Options: (a) keep the enum and bind through raw SQL with a cast; (b) migrate `record_type` to `text` plus `CHECK (record_type IN ('park', ...))`, which `Enum` handles cleanly, at the cost of a migration and losing "grows as each kind is added" being an enum alter. (b) is a one-way-ish schema change; decide with an ADR.
* Rust enums already used (`Status`, `RecordType`, `RevisionState`, `DatePrecision`) are text in the DB (`revision.state` is `text` generated), so those are fine.

## 6. PostGIS and raw expressions: PARTIAL

* Schema builder: `geometry()` (`DB/db/schema/blueprint.rs:396-397`) and `geography()` (`:401-403`), plus `spatial_index` (`:488-489`). Needs the extension (`:396`). No spatial Rust type: model docs list no geometry/geography type (`DOCS/models.md:180-200`), and `DOCS/schema.md:156,335` only mention the column.
* No `ST_*` helpers, and a PostGIS value would have to be read as `ST_AsGeoJSON(..)`/`ST_AsText(..)` text via raw selects and written through `ST_GeomFromText($1, 4326)` in raw SQL.
* Raw expressions are good: `db::raw!("sql {bind}")` works for conditions, selected columns, orderings and tables, with `{name}` binding and `{...list}` spreading: `DOCS/queries.md:695-731`. Examples: `.add_select([db::raw!("rank() over (...)").alias("position")])`, `.filter(db::raw!("score * {m} > {n}"))`, `.order_by(db::raw!(..).desc())`. Dynamic SQL needs `AssertSqlSafe(..)` (`:722`).
* PADB: no PostGIS columns exist yet in migrations, only the image (ADR 0015). So today a non-issue; a future coordinates column would be raw-SQL-only.

## 7. Relationships: YES

* `#[belongs_to]`, `#[has_many]`, `#[has_one]`, `#[belongs_to_many]`, `has_many_through`, `has_one_through`, morph relations; eager loading with `.with((Post::user, Post::comments))`, nested and constrained eager loads: `DOCS/model-relationships.md:14-16,41-91,96-160`. Wrapper types `BelongsTo<T>`, `HasMany<T>`, `HasOne<Option<T>>`. Implementation: `DB/model/relation.rs`, `DB/model/loaded.rs`.
* Foreign key defaults to `<snake_case_parent>_id`, overridable with `foreign_key`/`owner_key`: `DOCS/model-relationships.md:128,160`.
* PADB fit: `park -> park_name_history`, `park_status_history`, `area` (`park_id`) are plain `has_many`, replacing `load_histories_by_park` and `load_areas` with `park_id = ANY($1)` batching (`apps/api/src/parks.rs:656,716`, `area.rs:102`). `revision.record_id` is polymorphic by `record_type` with no FK (ADR 0012), so it is NOT a relation; use a manual query.
* A `contributor` row's `auth_user_id` key is a non-`id` column; `owner_key` supports it.

## 8. Composite primary keys: NO

* Model macro: "a model has one key; mark only one field `#[key]`": `MM/model.rs:1487` (and `:1657`). Open upstream issue #499 (see recheck, row 6).
* Schema builder does support `primary([...])` (`DOCS/schema.md:331`), so a table can have one, a model cannot map it.
* PADB's tables: every current table uses a single `uuid` or `bigint identity` id; I did not find a composite-PK table in migrations. Join/history tables use their own id plus `park_id`. Low impact today; would bite if a link table is added.

## 9. Partial dates: YES

* Any field type may be wrapped in `Option<T>` for nullable columns: `DOCS/models.md:106,154,180`. Integer fields `i16`, `i32`, `i64`, etc. are supported (`DB/model/mod.rs:262-307` key types; general field list at `DOCS/models.md:180-200`).
* `is_null()`/`is_not_null()` on `Option<T>` columns: `DOCS/models.md:533`.
* PADB fit: `year`, `month`, `day` as `Option<i16>`. Nothing is padded (ADR 0010); the `PartialDate` type and its `DatePrecision` stay in app code. Check constraints (month 1-12, etc.) stay in SQL.

## 10. Upserts and keyset pagination: PARTIAL

Upserts:

* Model `Model::upsert(rows, [unique cols], [update cols])` (`DOCS/models.md:1165-1187`) and builder `upsert` (`DB/db/builder/execute.rs:741`, returns `Result<u64>`), `insert_or_ignore` (`:705`), `values!` plus `db::excluded(col)` for computed updates (`DOCS/queries.md:808-840`). Postgres needs a unique index on the conflict columns.
* Not supported: `ON CONFLICT ... DO UPDATE ... WHERE <cond>` and `RETURNING` from an upsert (returns affected rows count, `returning: Returning::Nothing` at `execute.rs:770`). Upserts also skip hooks and events (`DOCS/models.md:1189`).
* PADB's onboarding upsert (`apps/api/src/contributor.rs:210-223`) uses a conditional `WHERE contributor.terms_version IS NULL` and `RETURNING`: stays raw.

Keyset (Change Feed, `/parks`, `/my/revisions`):

* `cursor_paginate(per_page)` on model (`DB/model/query.rs:280`) and table builders (`DB/pagination/query.rs:98`); fetches one extra row, base64 cursor of the last row's ordered column values, supports uuid (`DB/pagination/cursor.rs:144,171`), forward and previous links: `DOCS/pagination.md:123-190`. Order by a unique combination; ordered columns must be non-null: `DOCS/pagination.md:155`.
* Gaps: the cursor is opaque base64 JSON-ish, not the bare id. PADB's endpoints take `?cursor=<uuid>` and return `next` as an id (`apps/api/src/parks.rs:213,271`; `my_revisions.rs:54`), so an API-contract change, or hand-rolled `.filter(Park::id.gt(after)).order_by(Park::id).limit(n + 1)`, which works fine with the builder.
* Change Feed (ADR 0011): `change.id` is a `bigint identity` that can commit out of order (comment in `20261121000004_change.sql`), so a naive `id > cursor` can skip rows. The ORM gives no help with a safe cursor (e.g. `pg_snapshot_xmin`/`txid_current_snapshot()`-bounded reads); that logic would be raw SQL anyway.

## 11. Raw SQL / sqlx in the same transaction: YES

* `db::query!(tx, "SQL {binding}")` with `.insert()`, `.update()`, `.select()`, `.insert_returning_id()`: `DOCS/database.md:723-768`, `DB/db.rs:960-974`.
* Plain `db::query!(..)` inside the closure (no `tx`) joins the transaction anyway: `DOCS/database.md:769`. Model queries and raw queries interleave in one transaction.
* Real sqlx: `laravel::db::sqlx` re-export, `connection.query(..).bind(..)`, `acquire()`, and `tx.native()` ("run SQLx queries on `tx.native()` instead, so they join the transaction"): `DOCS/database.md:1080-1112`; `DB/db/transaction.rs:302`.
* Caveats: queries on a native connection skip Laravel's query listeners and sticky reads (`DOCS/database.md:1112`). `db::query!` is not compile-checked (recheck row 12). Postgres arrays: a `Value` cannot be a native Postgres array, so `= ANY($1)` with `&[Uuid]` must become `IN ({...ids})` or JSON, or go via native sqlx binding (`DB/db/neutral/value.rs:16-18`).

## Hardest PADB queries and write paths (`apps/api/src`)

Counts: 33 `sqlx::query*` sites (15 `parks.rs`, 5 `contributor.rs`, 5 `admin.rs`, 4 `area.rs`, 1 `my_revisions.rs`).

1. `lock_park` (`parks.rs:610-622`): `SELECT ... FOR UPDATE` then hand-assembling histories and areas. ORM can do it (item 1), but the read must happen inside the same transaction as the Revision write; fine with ambient transactions.
2. `save_changes` / `apply_changes` / `record_save` / `record_pending` (`parks.rs:~380-470`): the Revision (jsonb diff, `schema_version`) plus Change Feed row written in the same transaction as multi-table apply (Park, name history, status history, areas). Domain logic, not ORM mapping; stays an explicit service function. Best reason against hook-based Revisions.
3. Contributor onboarding upsert (`contributor.rs:210-223`): `ON CONFLICT (auth_user_id) DO UPDATE ... WHERE ... RETURNING`. Raw.
4. Keyset lists: `list_parks` (`parks.rs:258-267`, `($1::uuid IS NULL OR id > $1) AND ($2::char(2) IS NULL OR country = $2)`, fetch limit+1), `my_revisions.rs:166-180` (optional filters including `state`). Expressible with builder `filter`, `order_by`, `limit`; the nullable-parameter pattern becomes conditional builder chaining, which is cleaner. `char(2)` column maps to `String` with check constraints.
5. Batch loads `... WHERE park_id = ANY($1)` (`parks.rs:656,716`, `area.rs:102,176`): replaced by eager loading or `is_in`, but `area.rs:176` `DELETE ... WHERE id = ANY($1)` needs `is_in`/`IN (..)` spreading.
6. `revision.state` is a `GENERATED ALWAYS AS (CASE ...) STORED` text column (`20261203000002_revision_state.sql`); the model must treat it read-only (leave it out of creates or mark `#[default]`, `DOCS/models.md:154`). Whether a model update would try to write it was not verified.
7. `revision.superseded_fields text[]`: arrays cannot bind as a native Postgres array (`value.rs:16-18`); needs raw SQL via native sqlx or a migration to `jsonb`. Review/Reject/Demote flows (`admin.rs`, `revision.rs`) touching it stay raw.
8. `record_type` native enum on `revision` and `change` (item 5).
9. Change Feed ordering by `bigint identity` and the out-of-order-commit problem (ADR 0011, `20261121000004_change.sql` comment): raw SQL by nature.
10. Removing a Park: ADR 0016 locks and `410` Removed Park, `Rejecting an Accepted creation removes the Park` (git log `141c24c`): multi-table deletes plus Revision updates under a transaction; ORM per-row deletes would fire `deleting` hooks, but any bulk `delete` skips them.

## Raw SQL loses compile checking

The framework builds sqlx without the `macros` feature and `db::query!` is unchecked (`laravel-rust-0.2.0/Cargo.toml:525-535`; `DOCS/database.md:202`; recheck row 12). PADB's AGENTS.md and ADRs assume sqlx compile-checked SQL and migrations. Everything in items 1-11 that "stays raw" would also be unchecked unless an app-level `sqlx::query!` can be enabled (unconfirmed).

## Bottom line

* Eloquent-equivalent coverage for: transactions, locking, relations, eager loading, UUID v7 keys, JSON columns, nullable ints, simple upserts, offset or cursor pagination, raw expressions.
* Gaps that need raw SQL or schema changes: native Postgres enums (`record_type`), Postgres arrays (`superseded_fields`), composite PKs, conditional upsert with `RETURNING`, PostGIS types, bare-id cursors, safe Change Feed cursors.
* Hooks and events are not a substitute for ADR 0012's explicit Revision and Change writes.
