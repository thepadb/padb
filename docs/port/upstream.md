# Upstream forks

What to do when Laravel Rust, or a package built on it, lacks something the app needs. ADR 0022 is the rule; this page is how to follow it during the port. Deleted at Finalise with the rest of `docs/port/`.

## The rule

* **The app can supply it** through Laravel Rust's public API (a trait, a console command, a provider): build it in the app as a small stand-in shaped like the upstream feature, with a comment naming that feature, and delete it once a release has the feature.
* **The app can't** (the gap is inside Laravel Rust's code): fix it in our fork, wired in through Cargo `[patch]` pinned to a commit, when the first slice needs it. Keep the fork as small as possible: each patch is carried onto every release.
* **Never block on upstream.** Upstream PRs are optional, opened whenever the maintainer likes; nothing waits for them to merge.
* **Easy to merge.** Each fix is the smallest change that does the job, in the style of the code around it (naming, error handling, tests, comments), with no reformatting or drive-by refactors. Read the repo's `CONTRIBUTING.md` and pull request template first; the PR description follows them where they exist, and our usual PR style otherwise.
* **Never post upstream.** No issues, PRs or comments on any upstream repo. The maintainer opens every upstream issue and PR by hand; you write the PR description ready to paste.

## Stand-ins in the app

| Stand-in | For | Why | Draft |
| --- | --- | --- | --- |
| SMTP mail transport, implementing Laravel Rust's `Transport` trait, from `MAIL_HOST`, `MAIL_PORT`, `MAIL_USERNAME`, `MAIL_PASSWORD`, `MAIL_ENCRYPTION` (`none`, `starttls`, `tls`) | Laravel PHP's `smtp` mailer; upstream issue `laravel/rust-framework#500` | Mailpit and plain SMTP providers | `spike/src/mail/mod.rs` |
| `migrate:isolated` console command | Laravel PHP's `migrate --isolated`; related: `laravel/rust-framework#464` | Migrating on start with several instances (ADR 0017) | `spike/src/console/migrate_isolated.rs` |

## Forks

#162 (Upstream forks) makes them; a fix waits until the first slice that needs it. Each is a GitHub fork under the `thepadb` organisation:

* One branch per fix, branched from the upstream release tag the app uses, with a test for the fix; the fork's own suite passes.
* The branch's last commit message (or `LARAVEL-RUST.md`) holds its PR description, ready to paste, written as **Easy to merge** says. Where Laravel PHP has the feature, it names the precedent.
* One integration branch merging every fix branch. The app uses it; `LARAVEL-RUST.md` lists the fork branches.

The app points at the integration branch in the root `Cargo.toml`, pinned to a full commit SHA, never a branch name, for every crate the fixes touch (Laravel Rust is several crates, e.g. `laravel-rust-http` for the SSR address):

```toml
# Our fork until upstream releases these fixes. See ADR 0022
[patch.crates-io]
laravel-rust-http = { git = "https://github.com/thepadb/<fork>", rev = "<full commit sha>" }
```

To move the fork on, merge into the integration branch, then update `rev` and run every check. To go back to a release once it includes a fix: bump the exact pin (`=x.y.z`), remove the fix from the integration branch, or the `[patch]` entry once nothing is left, and run every check.

Forks the app needs (from the spike, `SPIKE.md`):

| Fork | Fix | Why | Draft |
| --- | --- | --- | --- |
| Laravel Rust | `INERTIA_SSR_URL`, passed to the SSR gateway's `.url()` | SSR as its own service (ADR 0026); 0.2.0 hard-codes `http://127.0.0.1:13714` | `laravel-rust-http` 0.2.0 `src/inertia/mod.rs:981-986` |
| Laravel Rust | A truncation test mode, like Laravel PHP's `DatabaseTruncation` | Tests that commit, to test locks and concurrency (ADR 0016); made by the first slice that tests a lock, not up front | None |
| Laravel Rust | `refresh_database` pointing every connection on the same database at the test copy | Tests through the `read_only` connection (ADR 0020) | `laravel-rust-database` 0.2.0 `src/db/migrations/refresh.rs:74-80` |
| `ivanfuhr/laravel-rust-typegen` | Support Laravel Rust 0.2 | Page prop types (ADR 0025) | `spike/typegen-laravel-rust-0.2.diff` |
| `rivervo/laravel-passkey` | Run its tests on Postgres as well as SQLite | We run on Postgres; today only SQLite is tested | A one-line harness change and a CI matrix |
| `rivervo/laravel-passkey` | Document and test autofill | Our sign-in form uses it (ADR 0013) | None |
| `rivervo/laravel-passkey` | A separate, looser throttle for the options routes | Autofill fetches options on every sign-in page load, so they share a limit with sign-in today | None |
| `rivervo/laravel-passkey` | Accept any integer user key | It requires `i64` today (ADR 0021) | None |

## Community packages

`laravel-passkey` (`rivervo/laravel-passkey`) works for the port with its own settings: raise `passkeys.throttle` in the app's config, and use an `i64` user key (ADR 0021). The spike also found that its sign-in redirect (`PasskeysConfig.redirect`) is `/` by default, so set it to send people back where they started, and that adding a passkey needs a recent password confirmation by default, which `management_middleware(..)` replaces with the app's own recent sign-in check, since passwordless people have no password to confirm. It was vetted before choosing it (`docs/research/laravel-passkey-review.md`, `docs/research/laravel-passkey-postgres.md`) as "use with caveats"; before shipping, read its `src/` (challenge storage, the user handle, unwraps), run its tests against Postgres, and try autofill. Known lower-risk issues the maintainer may raise: the user-handle secret falls back to `APP_KEY` then an empty string, there is no server-side challenge expiry, sign-in and confirmation share a challenge key, and deleting a passkey is unthrottled.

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
* Typegen on our fork.
* Migrating on start, with the lock, from two instances at once.
* The model-versus-schema test.

If one fails, record what and why in `LARAVEL-RUST.md` and stay on the release that passes.
