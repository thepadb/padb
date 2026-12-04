# laravel-passkey: test suite against PostgreSQL

Crate: `rivervo/laravel-passkey` 0.2.0 (clone at `/tmp/passkey-pg/laravel-passkey`, HEAD `87bcce0`).
Dependency: `laravel-rust` 0.2.0.

## Commands

* `git clone https://github.com/rivervo/laravel-passkey /tmp/passkey-pg/laravel-passkey`
* `cargo test` (SQLite baseline, unmodified crate)
* `cargo test --all-features` (also run as an initial baseline, same result)
* `docker run -d --name passkey-pg-test -e POSTGRES_PASSWORD=postgres -p 55432:5432 postgres:17` failed: port 55432 is held by an `ssh` tunnel, and the failed attempt left a `Created` container with the same name. Removed it and used `-p 55433:5432` instead.
* `docker exec passkey-pg-test psql -U postgres -c "CREATE DATABASE passkey;"`
* `TEST_DATABASE_URL='postgres://postgres:postgres@127.0.0.1:55433/passkey' cargo test --features postgres`
* `docker rm -f passkey-pg-test` (done; container removed)

## How the tests pick a database

* `tests/common/mod.rs` hard-codes `("DATABASE_URL", "sqlite::memory:")` in the `with_envs([...])` call of `configure_with`. This is the only switch. The crate has no `DATABASE_URL` or `DB_CONNECTION` handling of its own.
* laravel-rust 0.2.0 `with_envs` (`laravel-rust-0.2.0/src/foundation/mod.rs:481`) calls `Env::set`, which overwrites values, so a process environment variable would not win over the hard-coded value. The override therefore has to be inside the helper.
* Feature `postgres` (`Cargo.toml`) enables `laravel-rust/database-postgres`, which enables `sqlx/postgres`. The default connection is named `postgres`, so `DB_CONNECTION` is not needed.
* `refresh_database()` (used by the helper) clones a slot database per test from the base database. On SQLite this is in-memory and needs no slot. On Postgres it created `passkey_unit_1` to `passkey_unit_14` in the container, which confirms the Postgres path is used.

## SQLite baseline

* `cargo test`: exit 0.
  * unit (`src/lib.rs`): 1 passed
  * `tests/login.rs`: 14 passed
  * `tests/registration.rs`: 12 passed
  * doctests: 5 ignored
* Total: 27 passed, 0 failed.

## Harness diff

Saved at `/tmp/passkey-pg/harness.diff`. The only change is in `tests/common/mod.rs`:

```diff
@@ -49,6 +49,10 @@ pub fn configure_with(provider: PasskeysServiceProvider<User>) -> ApplicationBui
             ("APP_URL", ORIGIN),
             ("APP_KEY", "base64:2fl+Ktvkfl+Fuz4Qp/A75G2RTiWVA/ZoKZvp6fiiM10="),
         ])
+        .with_envs([(
+            "DATABASE_URL",
+            std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| "sqlite::memory:".to_owned()),
+        )])
         .with_providers(|providers| {
```

* The original `sqlite::memory:` line is left in place, and the new call overrides it only when `TEST_DATABASE_URL` is set.
* No other file changed. Nothing was committed.
* After the change, plain `cargo test` (no env var) still passes: 27 of 27.

## PostgreSQL results

`TEST_DATABASE_URL=... cargo test --features postgres` against `postgres:17`:

* unit: 1 passed
* `tests/login.rs`: 14 passed
* `tests/registration.rs`: 12 passed
* doctests: 5 ignored
* Total: 27 passed, 0 failed. Log at `/tmp/passkey-pg/pg-run1.log`.

## Failures

None. No Postgres incompatibility surfaced, so there is nothing to classify as a crate bug or harness problem.

Points checked against the Postgres run, which passed:

* `passkeys.credential` is a `json` column (`database/migrations/2024_01_01_000000_create_passkeys_table.rs:10`). Round-trips through `serde_json::Value` work.
* `last_used_at` and `timestamps()` map to Postgres timestamps. Covered by the login and registration tests.
* `credential_id` has a unique index. Postgres and SQLite both compare case-sensitively for this, so no difference is expected.
* Foreign key with `cascade_on_delete` on `user_id`. Covered by the suite's user setup and deletion paths.

## Upstream PR

Worth opening, as a small change:

* The harness change is additive, keeps SQLite as the default, and is driven by one environment variable.
* A CI matrix over `sqlite` and `postgres` would catch driver regressions. The README currently says tests run on SQLite only, and `cargo test --all-features` does not exercise Postgres. It only compiles the drivers, because the helper still uses the SQLite URL.
* Caveat: CI is a reusable workflow (`rivervo/.github/.github/workflows/laravel-rust-package.yml@main`). I did not inspect it, so I cannot say whether it accepts a matrix or extra services. A Postgres service container would also be needed.
* A possible cleaner alternative is a `[features]` switch or `.env.testing`, but the env-var override is the smallest change.

## Caveats

* Run on macOS with Docker, `postgres:17`, one run per configuration. No MySQL run.
* The `sqlite` dev-dependency stays enabled during the Postgres run. This is harmless because `is_in_memory` only checks SQLite URLs.
* The container is removed, so the `passkey_unit_*` slot databases are gone too. The `/tmp/passkey-pg` clone and logs remain.
