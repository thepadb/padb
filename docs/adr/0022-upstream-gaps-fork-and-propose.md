# Upstream gaps: in the app where we can, a small fork where we can't, never blocked on upstream

Laravel Rust is young, and lacks some of what Laravel PHP has. When the app needs something it lacks, the answer depends on whether the app can supply it through Laravel Rust's public API.

**The app can supply it: build it in the app.** Where Laravel Rust has an extension point (a trait, a console command, a service provider), the app fills the gap itself, written as Laravel would and shaped like the upstream feature, so it can be deleted once upstream has it.

* Each one is small, lives in one place, and carries a comment naming the upstream feature it stands in for (`// Stand-in for Laravel PHP's ... until Laravel Rust has it. See ADR 0022`).
* When a release includes the feature, the app moves to it and deletes the stand-in.
* Today: an SMTP mail transport, through Laravel Rust's `Transport` trait (Laravel Rust bundles only Resend, SES and log; upstream issue `laravel/rust-framework#500`), and a `migrate:isolated` console command (ADR 0017).

**The app can't: fix it in a fork, kept as small as possible.** Where the gap is inside Laravel Rust's own code, with no extension point, fix it in a fork.

* Forks are GitHub forks under the `thepadb` organisation, with one branch per fix, each branched from the upstream release tag the app uses, and one integration branch merging them all.
* The app uses the integration branch through Cargo's `[patch.crates-io]`, pinned to a commit (`git = "...", rev = "<sha>"`), never a branch name, so builds stay reproducible.
* Each fix has its own test in the fork, and the fork's own suite passes.
* A fix is made when the first slice needs it, not before.
* Once a release includes the fix, the app moves back to that release and drops it from the fork; once a fork has no fixes left, `[patch]` goes.
* If upstream declines a fix, it moves into the app, or a crate of our own, and the fork goes.
* Today: in Laravel Rust, a configurable SSR address, `INERTIA_SSR_URL` (ADR 0026), `refresh_database` covering every connection on the same database (ADR 0020), and a truncation test mode like Laravel PHP's `DatabaseTruncation`, so tests can commit and so test locks and concurrency (ADR 0016); in `laravel-rust-typegen`, support for Laravel Rust 0.2 (ADR 0025).

**Upstream PRs are optional and never block.** The app never waits for upstream: stand-ins and forks are what it runs on. Where Laravel PHP has the feature, the maintainer may propose a fix upstream as a PR from its fork branch, or a stand-in as a PR to Laravel Rust, whenever it suits; precedent in Laravel PHP gives it a good chance of acceptance. Where Laravel PHP lacks it too, the app builds it the Laravel way, and the maintainer may later offer the working code upstream, or as a separate crate:

* Magic links and signing out everywhere without a password (ADR 0013).
* Native Postgres enums: text with a CHECK until then (ADR 0024).
* Composite keys on models (`laravel/rust-framework#499`): an `id` key and a unique index until then.
* Column types in model metadata, which would let the schema test check types, and compile-checked queries, which have precedent in Rust but not in Laravel PHP.
* `JsonSchema` for Laravel Rust's `Uuid`, so view structs could hold one (ADR 0025).

Some things never go upstream: checking models against the database is a test in our repo (ADR 0024), as Laravel PHP leaves it to a separate package.

Community packages follow the same rule: use the package's own settings and extension points first. `laravel-passkey` works with its settings alone, but we fix it too, through a fork pinned the same way: running its tests on Postgres as well as SQLite, documenting and testing autofill, a separate, looser throttle for the options routes, and accepting any integer user key (see `docs/port/upstream.md`).

Every fix is written to be easy to merge: the smallest change that does the job, touching nothing it doesn't need to, in the style of the code around it (naming, error handling, tests, comments), with no reformatting or drive-by refactors. Its PR description follows the repo's `CONTRIBUTING.md` or pull request template where it has one, and our usual PR style otherwise.

Agents never post upstream: no issues, PRs or comments. The maintainer opens every upstream issue and PR by hand; agents write the description ready to paste.

We chose this over forking for every gap because each fork patch has to be carried onto every new Laravel Rust release, which moves fast, while code behind a public extension point keeps working across releases and is ours to delete. We chose it over working around gaps freely in the app because a stand-in shaped like the upstream feature is easy to delete, while an ad-hoc workaround tends to stay forever. We chose it over waiting for upstream because the app must not block on another project's timetable.
