# Upstream gaps: use released Laravel Rust and adapt the app

Laravel Rust is young, and lacks some of what Laravel PHP has. When the app needs something it lacks, the answer depends on whether the app can supply it through Laravel Rust's public API.

**The app can supply it: build it in the app.** Where Laravel Rust has an extension point (a trait, a console command, a service provider), the app fills the gap itself, written as Laravel would and shaped like the upstream feature, so it can be deleted once upstream has it.

* Each one is small, lives in one place, and carries a comment naming the upstream feature it stands in for (`// Stand-in for Laravel PHP's ... until Laravel Rust has it. See ADR 0022`).
* When a release includes the feature, the app moves to it and deletes the stand-in.
* Today: an SMTP mail transport, through Laravel Rust's `Transport` trait (Laravel Rust bundles only Resend, SES and log; upstream issue `laravel/rust-framework#500`), and a `migrate:isolated` console command (ADR 0017).
* Tests that need committed transactions use PADB's own `with_truncated_database` helper in `src/testing.rs`, a stand-in for Laravel PHP's `DatabaseTruncation`. It truncates a dedicated disposable database without wrapping the test in a transaction. It does not require a framework fork or patch.

**The app can't: change its approach.** Use published Laravel Rust releases rather than carrying a framework fork. If upstream declines a change, adapt the app or its deployment. SSR shares the app's network namespace (ADR 0026). API HTTP tests use the default test connection (ADR 0020).

**Upstream PRs are optional and never block.** Where Laravel PHP has the feature, the maintainer may propose a fix or a stand-in upstream. Where Laravel PHP lacks it too, the app builds it the Laravel way, and the maintainer may later offer the working code upstream, or as a separate crate:

* Magic links and signing out everywhere without a password (ADR 0013).
* Native Postgres enums: text with a CHECK until then (ADR 0024).
* Composite keys on models (`laravel/rust-framework#499`): an `id` key and a unique index until then.
* Column types in model metadata, which would let the schema test check types, and compile-checked queries, which have precedent in Rust but not in Laravel PHP.
* `JsonSchema` for Laravel Rust's `Uuid`, so view structs could hold one (ADR 0025).

Some things never go upstream: checking models against the database is a test in our repo (ADR 0024), as Laravel PHP leaves it to a separate package.

Use released community packages where compatible. A temporary, commit-pinned compatibility patch remains for `laravel-rust-typegen` while its released version targets Laravel Rust 0.1, pending [upstream PR #11](https://github.com/ivanfuhr/laravel-rust-typegen/pull/11), which targets Laravel Rust 0.3, so removing the patch also means upgrading. Remove it once a compatible upstream release is available (see [#162](https://github.com/thepadb/padb/issues/162)). Upgrade Laravel Rust, OpenAPI, Passkey and typegen as a compatible set: framework providers and Inertia types from different framework versions are not interchangeable. Today that holds the app on Laravel Rust 0.2: `laravel-openapi` 0.3 and `laravel-passkey` 0.4 need Laravel Rust 0.3, which the typegen patch doesn't support.

Upgrade by following the [framework upgrade skill](../../.agents/skills/upgrading-laravel-rust/SKILL.md).

Every fix is written to be easy to merge: the smallest change that does the job, touching nothing it doesn't need to, in the style of the code around it (naming, error handling, tests, comments), with no reformatting or drive-by refactors. Its PR description follows the repo's `CONTRIBUTING.md` or pull request template where it has one, and our usual PR style otherwise.

Agents never post upstream: no issues, PRs or comments. The maintainer opens every upstream issue and PR by hand; agents write the description ready to paste.

We chose this over forking for every gap because each fork patch has to be carried onto every new Laravel Rust release, which moves fast, while code behind a public extension point keeps working across releases and is ours to delete. We chose it over working around gaps freely in the app because a stand-in shaped like the upstream feature is easy to delete, while an ad-hoc workaround tends to stay forever. We chose it over waiting for upstream because the app must not block on another project's timetable.
