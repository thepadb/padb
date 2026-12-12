# Upstream releases and app workarounds

What to do when Laravel Rust, or a package built on it, lacks something the app needs. ADR 0022 is the rule; this page is how to follow it during the port. Deleted at Finalise with the rest of `docs/port/`.

## The rule

* **The app can supply it** through Laravel Rust's public API (a trait, a console command, a provider): build it in the app as a small stand-in shaped like the upstream feature, with a comment naming that feature, and delete it once a release has the feature.
* **The app can't**: change the app's approach or its deployment rather than carrying a Laravel Rust fork.
* **Never block on upstream.** Upstream PRs are optional, opened whenever the maintainer likes; nothing waits for them to merge.
* **Easy to merge.** Each fix is the smallest change that does the job, in the style of the code around it (naming, error handling, tests, comments), with no reformatting or drive-by refactors. Read the repo's `CONTRIBUTING.md` and pull request template first; the PR description follows them where they exist, and our usual PR style otherwise.
* **Never post upstream.** No issues, PRs or comments on any upstream repo. The maintainer opens every upstream issue and PR by hand; you write the PR description ready to paste.

## Stand-ins in the app

| Stand-in | For | Why | Draft |
| --- | --- | --- | --- |
| SMTP mail transport, implementing Laravel Rust's `Transport` trait, from `MAIL_HOST`, `MAIL_PORT`, `MAIL_USERNAME`, `MAIL_PASSWORD`, `MAIL_ENCRYPTION` (`none`, `starttls`, `tls`) | Laravel PHP's `smtp` mailer; upstream issue `laravel/rust-framework#500` | Mailpit and plain SMTP providers | `spike/src/mail/mod.rs` |
| `migrate:isolated` console command | Laravel PHP's `migrate --isolated`; related: `laravel/rust-framework#464` | Migrating on start with several instances (ADR 0017) | `spike/src/console/migrate_isolated.rs` |
| `with_truncated_database` | Laravel PHP's `DatabaseTruncation` | Park save tests that need committed transactions and independent connections | `src/testing.rs` |

## Release compatibility

Use published Laravel Rust `0.2.0`, `laravel-openapi` `0.2.0` and `laravel-passkey` `0.2.0`. OpenAPI `0.3.0` and Passkey `0.4.0` require Laravel Rust `0.3`, while the typegen compatibility patch requires Laravel Rust `0.2`. Loading both versions does not work: the framework's service provider and Inertia types are distinct.

The only temporary patch is `laravel-rust-typegen`, pinned to a commit for Laravel Rust 0.2 compatibility pending [upstream PR #8](https://github.com/ivanfuhr/laravel-rust-typegen/pull/8) and a compatible release. The published typegen release targets Laravel Rust 0.1. Remove the patch once a published version supports the selected framework release, then revisit the framework and Passkey upgrade.

In Compose, SSR shares the app's network namespace to use Laravel Rust's default loopback address (ADR 0026). The API keeps the default test connection with `refresh_database`; production and development use the separate read-only connection (ADR 0020).

## Community packages

PADB uses published `laravel-passkey` 0.2.0 with its `i64` user key and package migration (ADR 0021). The app mounts the package handlers so it can store the validated intended path before issuing options, stamp the session after passkey sign-in, and check for a recent sign-in instead of a password confirmation when adding a passkey. Passkey sign-in and management require completed Onboarding. The login and registration routes allow 60 requests per minute so the sign-in page can request autofill options on load. Removing a passkey uses the package's ownership check and does not require a recent sign-in.

The package was vetted before choosing it (`docs/research/laravel-passkey-review.md`, `docs/research/laravel-passkey-postgres.md`) as "use with caveats". Known limitations: the user-handle secret falls back to `APP_KEY` then an empty string, there is no server-side challenge expiry, sign-in and confirmation share a challenge key, and deleting a passkey is unthrottled.

## The Laravel way first

Where Laravel PHP lacks it too, the app does it the Laravel way (ADR 0024, ADR 0013), and these are proposals for later, not blockers:

* Enums: `enumeration(..)` (text and a CHECK) with `#[derive(Enum)]`; propose native Postgres enums.
* Multi-column keys: an `id` key and a unique index on, e.g., `(park_id, position)`; propose on `laravel/rust-framework#499`.
* Conditional updates (Onboarding, which must refuse a user already onboarded, ADR 0013): one update whose `where` matches only a row in the right state, refused when it changes no row; never `first_or_create` where a second must be refused.
* `superseded_fields` and other lists: a `Json<Vec<String>>` column.
* Checking models against the schema: a test in our repo, never upstream; propose column types in model metadata, and sqlx-style compile-checked queries, later.
* `JsonSchema` for `Uuid`: view structs hold IDs as strings until then.
* Magic links: `url::temporary_signed_route`, a single-use token in the cache, then `auth.login`.
* Signing out everywhere without a password: `session_version` on the user, checked by middleware. Propose it as a Laravel-style API.

## Checking a new Laravel Rust release

Before the first slice, and before any upgrade during the port: read the release's `docs/upgrade.md`, then rerun the spike's checks against it, on the spike branch or a scratch app. Each must still pass:

* An Inertia page rendered on the server, in Compose.
* The Park model: `enumeration`, UUIDv7 keys, a JSON list column, a history table with an `id` key and unique index, and a save with a transaction, a lock and a Revision.
* Passkey sign-in, with autofill.
* A magic link over SMTP, through our transport, to Mailpit.
* `/api/v1` on the read-only role, documented by `laravel-openapi`.
* Typegen with the selected Laravel Rust release.
* Migrating on start, with the lock, from two instances at once.
* The model-versus-schema test.

If one fails, record what and why in `LARAVEL-RUST.md` and stay on the release that passes.
