# Laravel Rust exploration (local only)

This worktree explores rewriting PADB in Laravel Rust. It is deliberately **local only**.

## Why there's no issue

* We may change our minds, so nothing goes on GitHub yet: no issue, no pushed branch, no PR.
* That breaks the AGENTS.md rule that every change starts from an issue, on purpose.
* Branch `laravel-rust` and worktree `.claude/worktrees/laravel-rust` have no issue number, so `just cleanup <issue>` never matches them.

## When we commit to the rewrite

* Open an umbrella issue and record the decision in a new ADR.
* Rename the branch to `<issue>-laravel-rust` and move the worktree to `.claude/worktrees/<issue>`.
* Turn the open questions below into native GitHub decision tickets.

## Context

* Research: `docs/research/laravel-rust-rewrite.md`.
* Direction so far: one Laravel Rust app (internal API folded in, public `/v1` API kept), Inertia + React + shadcn/ui, routing in Laravel Rust, Laravel ORM acceptable.
* No users yet, so password hashes and sessions need no migration.

## Upstream PRs to Laravel Rust

Parity with Laravel PHP, so there's precedent and a good chance of acceptance. Open an issue upstream to agree the design before each PR.

* **SMTP mail transport:** Laravel PHP's default mailer is SMTP; Laravel Rust bundles only Resend, SES and log. Needed for Mailpit locally and plain SMTP providers. Upstream issue #500 already open.
* **`migrate --isolated`:** Laravel PHP takes a lock so only one server migrates at a time; Laravel Rust's `migrate` takes none. Needed to keep ADR 0017's "migrate on start". Related: #464 (open) asks for a public `Migrator` API, which would let us lock and migrate at boot ourselves.

Proposals beyond PHP parity (no precedent, so build in the app first, then offer working code via an upstream issue; may land better as a separate crate):

* **Magic links:** signed-URL sign-in. Not in Laravel PHP core either.
* **Revoke all sessions without a password:** Laravel PHP's `logoutOtherDevices` needs the password, which passwordless (passkey/magic-link) users don't have. Frame it as a Laravel-style API, not a Better Auth port.

Not upstream: checking models against the database. Eloquent doesn't do this either (PHP uses the separate `barryvdh/laravel-ide-helper`), so keep it as a test in our repo or a separate crate.

## Decisions

* **Auth: Laravel Rust's native auth, not Better Auth.** Drops the Node auth service and the JWT bridge; fits "as if built in Laravel from the start". better-auth-rs ruled out.
  * Passkeys: community package `rivervo/laravel-passkey` (Rust port of first-party PHP `laravel/passkeys`), with first-party JS client `@laravel/passkeys`. Vetted 2026-12-04, verdict "use with caveats":
    * Good: same 7 routes as PHP so `@laravel/passkeys` works unchanged (per README and tests); crypto delegated to `webauthn-rs-core`; ~26 end-to-end tests with real signatures (replay, ownership, throttling); confirm step sets `password_confirmed_at`; MIT.
    * Caveats: 2 days old, 2 authors, 0 stars, 67 downloads; tests run on SQLite only; no autofill/conditional UI; user verification and resident key hard-coded to "required"; needs `laravel-rust` 0.2.
    * Postgres: all 27 tests pass on Postgres 17 with a one-line test-harness change (`TEST_DATABASE_URL`); see `docs/research/laravel-passkey-postgres.md`. PR candidate: that change plus a SQLite + Postgres CI matrix.
    * Code review (`docs/research/laravel-passkey-review.md`, key lines spot-checked): ceremony sound, checks delegated to `webauthn-rs-core`, no `unsafe`/TODOs/request-path unwraps. Session ID: `auth.login` regenerates it (`laravel-rust-http` 0.2.0 `src/auth/guard.rs:617,690`), so no fixation issue. Fix: user-handle secret falls back to `APP_KEY` then empty string (`config.rs:130-135`); options route throttled 6/min (`provider.rs:170`), too low for autofill page loads. Low: no server-side challenge expiry, login and confirm share a challenge key, delete unthrottled.
    * Autofill: already works end to end. Server returns empty `allowCredentials`; `@laravel/passkeys` 0.4.1 supports `mediation: 'conditional'`. Our side: `autocomplete="username webauthn"` plus one option. Only gap is the throttle above. PR candidate (S): docs + test for autofill, and a separate throttle for the options route.
    * Before shipping: pin with an exact `=x.y.z` (our convention for all deps), read `src/` (challenge storage, user handle, unwraps), run its tests against Postgres, try autofill. Contribute fixes upstream to it.
  * Magic links: our own, `url::temporary_signed_route` + `auth.login`.
  * Sign out everywhere: our own `session_version` on the user, checked by middleware.
  * Recent sign-in check before account deletion: `signed_in_at` in the session; re-confirm by passkey, password or fresh magic link.

## Open questions

* Rechecked against `laravel-rust` 0.2.0 (`docs/research/laravel-rust-0.2-recheck.md`): every gap still stands. Composite keys: #499 open. Password-confirm middleware: #505 closed "not planned" (the passkey package's confirm step covers us). TS route helpers: #506 closed "not planned". Still unconfirmed until built: utoipa on handlers, native Postgres enums via `Enum`/`Embed`, sqlx `query!` in the app.
* 0.2.0 breaking change to note: `migrations!` must be declared at module level.
* ORM schema checking: a test in our repo, or a separate crate?
* Community ports to evaluate (from [package-port](https://package-port.laravel.cloud/)): `laravel-openapi` (Scramble port) for OpenAPI, `laravel-rust-typegen` (Wayfinder-like) for TS types. Check maturity before relying on them.
* OpenAPI generation (utoipa on Laravel handlers?) and TypeScript types for Inertia props.
* Drift: rebase onto `main` often; every feature landing on `main` must be ported.
