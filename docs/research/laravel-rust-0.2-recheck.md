# Laravel Rust 0.2.0 recheck of PADB gaps

Recheck, 4 December 2026. Against crates.io `laravel-rust` 0.2.0 (local registry source, read only, nothing built or run) and upstream `laravel/rust-framework` tag `v0.2.0` (commit `9d3d535`, "Release 0.2.0", 4 Dec 2026). Follows on from [laravel-rust-rewrite.md](laravel-rust-rewrite.md), which was written against 0.1.6.

Path base: `laravel-rust-0.2.0/` is the crate root (`docs/`, `src/`, `Cargo.toml`). `laravel-rust-<name>-0.2.0/` is a sibling crate in `/Users/harryc/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`. Upstream paths are at tag `v0.2.0`.

## Table

| Gap | 0.1.6 | 0.2.0 | Evidence | Upstream issue/PR |
|---|---|---|---|---|
| 1. SMTP mail transport | No (Resend, SES, log) | **No.** Still Resend, SES, log, plus `FailoverTransport` and a fake. The only mail change is an SES sender display-name fix | `laravel-rust-0.2.0/docs/mail.md:34`; `laravel-rust-notifications-0.2.0/src/mail/transport.rs:144` (LogTransport); `resend.rs`, `ses.rs` | [#500](https://github.com/laravel/rust-framework/issues/500) open (SMTP for self-hosted apps, 2 comments); cites closed [#196](https://github.com/laravel/rust-framework/issues/196) ("we not doing this"). Display-name fix: commit `0e7f858` (#791) |
| 2a. `migrate` lock / `--isolated` | No lock; no `--isolated` | **No.** Still no lock; no `--isolated` flag | `laravel-rust-0.2.0/docs/migrations.md:237` ("does not acquire a distributed lock"); `laravel-rust-0.2.0/src/db/commands.rs:186-200` (`migrate` takes `--database`, `--force`, `--schema-path`, `--schema-only`, seed options only) | None for a lock. [#464](https://github.com/laravel/rust-framework/issues/464) open (public programmatic API to run migrations, 0 comments). [#795](https://github.com/laravel/rust-framework/issues/795) open (packages hook `migrate:fresh`) |
| 2b. Boot hook runs migrations | Unconfirmed | **Unconfirmed, probably no public route.** `Migrator` is `pub` with `pub fn migrate` (`laravel-rust-database-0.2.0/src/db/migrations.rs:170,232`), but `laravel::db` re-exports `Migrations`, not `Migrator` (`laravel-rust-0.2.0/src/db/mod.rs:43-61`). Boot hooks can return errors and stop the app (`docs/lifecycle.md:47`) | As left | #464 (above) |
| 3. OpenAPI generation | No | **No.** No `openapi`, `utoipa` or `ToSchema` in docs or source | Grep of `laravel-rust-0.2.0/docs` and all `laravel-rust-*-0.2.0/src` finds nothing | [#421](https://github.com/laravel/rust-framework/issues/421) open (read `RouteTable` from handlers). [#679](https://github.com/laravel/rust-framework/issues/679) open (describe column types and relations in `Model::META`). Neither is OpenAPI |
| 3b. `#[utoipa::path]` on handlers | Unconfirmed | **Unconfirmed** (not built) | N/A | N/A |
| 4. TypeScript types for routes / Inertia props | No | **No.** Prop types still hand-written; no generator crate (no `ts-rs`, `specta`, `typeshare`) | `laravel-rust-0.2.0/docs/inertia.md:71` (TS scaffolding only) | [#506](https://github.com/laravel/rust-framework/issues/506) closed, NOT_PLANNED |
| 5. Native Postgres enums (`CREATE TYPE`) | No | **No.** `#[derive(Enum)]` stores serde names in a text column. Schema `enumeration` is text with allowed values. No `CREATE TYPE` builder. Schema inspection reads pg enum types, for dumps only | `laravel-rust-0.2.0/docs/models.md:212-235`; `docs/schema.md:143`; `laravel-rust-database-macros-0.2.0/src/lib.rs:32`; `laravel-rust-database-0.2.0/src/db/schema/inspect.rs:126` | None found (searched "native enum", "CREATE TYPE", "enum postgres") |
| 6. Composite PKs on models | No | **No.** Model macro rejects more than one key. Schema `primary([...])` exists, models don't | `laravel-rust-model-macros-0.2.0/src/model.rs:1487` and `:1657` ("a model has one key; mark only one field `#[key]`"); `docs/schema.md:331` | [#499](https://github.com/laravel/rust-framework/issues/499) open (composite primary keys, 2 comments) |
| 7. `db::Embed` with native enum | No | **No.** `Embed` exists (multi-column values, `#[embed(prefix)]`), but enum values bind as text, so a native enum column isn't covered | `laravel-rust-0.2.0/docs/models.md:333-357` | None found. Native-enum binding behaviour **Unconfirmed** (not built) |
| 8. Revoke all sessions without password change | Partly (`update_password`, needs current password) | **Partly, unchanged.** `update_password` with `current_password` signs out other devices. `logout` clears the current session and invalidates "remember me" cookies on all devices. No standalone revoke-all | `laravel-rust-0.2.0/docs/authentication.md:386-389` (logout), `:415-437` (other devices) | None found ("revoke sessions", "logout other devices") |
| 9. `auth.login` regenerates session ID | Yes (`attempt` regenerates) | **Yes.** `login` and `attempt` share `start_session`, which calls `session.regenerate()` before storing the user | `laravel-rust-http-0.2.0/src/auth/guard.rs:486` (`login`), `:616-618` (`log_in`), `:638` (`attempt_login`), `:690-691` (`start_session`); `docs/session.md:250`. `guard.rs` unchanged between v0.1.6 and v0.2.0 | N/A |
| 10. Magic links / temporary signed URLs | Signed URLs present; no magic links | **Signed URLs present** (`url::temporary_signed_route`). **Magic links still not built in** ("magic" appears nowhere in docs or source) | `laravel-rust-0.2.0/docs/urls.md:198-204`; `laravel-rust-core-0.2.0/src/time/moment.rs:19` | None found |
| 11. Password-confirm middleware | No | **No.** No `password.confirm` or `password_confirmed_at`. Only a `current_password` validation rule, used inline | `laravel-rust-0.2.0/docs/authentication.md:423` (`#[validate(required, current_password)]`); `laravel-rust-http-0.2.0/src/http/input.rs:865` (`PASSWORD_FIELDS`) | [#505](https://github.com/laravel/rust-framework/issues/505) closed, NOT_PLANNED (two-factor and password confirmation) |
| 12. Schema-checked queries | No (`db::query!` unchecked) | **No.** `db::query!` still unchecked. Framework builds sqlx without `macros`. `laravel::db::sqlx` is re-exported, so app-level `sqlx::query!` may be possible | `laravel-rust-0.2.0/docs/database.md:202`; `laravel-rust-0.2.0/Cargo.toml:525-535` (sqlx features: runtime-tokio, tls-rustls-ring, time, bigdecimal, uuid, json); `docs/database.md:1080-1108` | None found. Enabling sqlx `macros` in an app: **Unconfirmed** (not built) |
| 13a. Passkeys / WebAuthn | No | **No.** Nothing in docs or source | Grep of `passkey`, `webauthn` finds nothing | None found |
| 13b. Inertia SSR | Yes | **Yes, unchanged** | `laravel-rust-0.2.0/docs/inertia.md:936` | N/A |
| 13c. Postgres / PostGIS | Spatial columns only | **Spatial columns only.** `geometry` and `geography` schema columns (PostGIS needed), `spatial_index`. No spatial model type | `laravel-rust-0.2.0/docs/schema.md:156,335`; `docs/models.md` (no spatial type) | None found |

## Notes

* **Breaking for a new app (0.2.0 upgrade guide):** `laravel::db::migrations!` must be declared at module level (`laravel-rust-0.2.0/docs/upgrade.md`, v0.2.0 section): `laravel::db::migrations!(fn migrations = "database/migrations");`, then `migrations()` in `src/app.rs`. `schema!` unchanged. Upstream confirms this is the only breaking API change listed.
* **Behaviour changes in 0.2.0 (`docs/upgrade.md`):**
  * Sticky DB connections default to `true` (`DB_STICKY`). Only matters with read replicas.
  * A zero `Decimal` with positive scale now formats as `"0.00"`. Check any tests or JSON snapshots for stringified zero decimals.
  * JSON key budget is 10x `LimitBody` (20 MB at the default), returning `413`. Validation error payloads are capped at 256 KB.
  * Optional migration to index database queue `jobs` on `(queue, id)`.
* **Not in 0.2.0:** no changelog file in the crate or repo. Upstream has no GitHub Releases objects (only tags); the release notes are `docs/upgrade.md`, added in commit `8e0b66e`.
* **Correction to the 0.1.6 note:** commit `ac8c82a` is not the 0.1.6 tag. `gh api repos/laravel/rust-framework/compare/v0.1.6...v0.2.0` lists it as a commit after 0.1.6 (JSON key budget, part of 0.2.0). The note's line references are to a pre-0.2.0 main commit. The conclusions above still hold because `crates/http/src/auth/`, `src/db/commands.rs`, the migrations core and the model macros are not in the v0.1.6...v0.2.0 changed-file list (only `macros/database/src/migrations.rs`, the SES mail file, and typed validation changed, among others).
* **Upstream typed validation:** `crates/http/src/validation/typed.rs` (+880 lines) and `decoded.rs` were rewritten in 0.2.0 for speed (commits `5f884f0`, `ab97e27`). No API change is documented, but re-run input tests when upgrading.
* **Still open and relevant:** [#464](https://github.com/laravel/rust-framework/issues/464) (programmatic migrations, would enable a locked boot-hook migrate), [#499](https://github.com/laravel/rust-framework/issues/499) (composite keys), [#500](https://github.com/laravel/rust-framework/issues/500) (SMTP).

## Unconfirmed

* Boot hook running migrations safely (2b): no public `Migrator` path found in the facade. Not built.
* `#[utoipa::path]` on Laravel handlers (3b). Not built.
* Native enum binding through `#[derive(Enum)]` or `db::Embed` (5, 7). Only text binding is documented.
* Using sqlx `macros` in an app to schema-check queries (12). Not built.
* Revoke-all sessions without a password change (8): no API found, but `logout`'s remember-cookie scope across sessions was not tested.
