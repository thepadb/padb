# Laravel Rust port

PADB is being ported to Laravel Rust. Decided 2026-12-07: port now, then build every remaining issue in Laravel Rust.

## Plan

* **Freeze:** `main` at `a9e6cfc` (#105 done, nothing in progress). No other work proceeds until the port is done.
* **Order:** spike, then `/to-spec`, then `/to-tickets` on GitHub. Spec: #157; children #158 to #161; slices #162 to #173 under #159.
* **Issues:** an umbrella Laravel Rust port issue with four children, in order:
  1. Update documentation (AGENTS.md, time-traveller ADR rewrites, Devin's onboarding docs, PR rules for the port branch).
  2. Port: a parent with as many tracer-bullet vertical slices as needed. Each slice covers the whole stack: migration, model, page, `/api/v1` endpoint, console command, ported tests.
  3. Update the open issues' descriptions for the new stack (#111 to #153 and the rest; close ones the port makes pointless, e.g. #147).
  4. Finalise: delete `apps/`, `packages/` and the old CI, fast-forward `main`, make `main` the default branch again, deploy production.
* **Branches:** `laravel-rust` keeps its name and is the default branch during the port; slice branches are `<n>-<slug>` and target it, so `Closes #n` links work.
* **Protection:** repo-wide rebase only (turn off squash and merge commits); a ruleset on `laravel-rust` and `main` requiring PRs, linear history, no force pushes, no deletion; required CI checks added once the port has its own CI. No required approvals.
* **Environments:** `staging.thepadb.org` deploys `laravel-rust`. `thepadb.org` stays undeployed (404) until Finalise, so there are still no users or data to migrate. No `laravel` subdomain.

## Context

* Research: `docs/research/laravel-rust-rewrite.md`.
* Direction so far: one Laravel Rust app (internal API folded in, public `/v1` API kept), Inertia + React + shadcn/ui, routing in Laravel Rust, Laravel ORM acceptable.
* No users yet, so password hashes and sessions need no migration.

## Upstream PRs to Laravel Rust

Parity with Laravel PHP, so there's precedent and a good chance of acceptance. Each fix sits on its own branch in our fork; the maintainer opens the PR by hand. Agents never post upstream (no issues, PRs or comments).

* **SMTP mail transport:** Laravel PHP's default mailer is SMTP; Laravel Rust bundles only Resend, SES and log. Needed for Mailpit locally and plain SMTP providers. Upstream issue #500 already open.
* **`migrate --isolated`:** Laravel PHP takes a lock so only one server migrates at a time; Laravel Rust's `migrate` takes none. Needed to keep ADR 0017's "migrate on start". Related: #464 (open) asks for a public `Migrator` API, which would let us lock and migrate at boot ourselves.
* **Configurable SSR address (`INERTIA_SSR_URL`):** Laravel PHP has `inertia.ssr.url`; Laravel Rust hard-codes `http://127.0.0.1:13714` (`laravel-rust-http` 0.2.0 `src/inertia/mod.rs:981-986`) though the underlying `inertia-laravel-rust` already has `.url()`. Needed so the SSR service can be its own container.
* **Truncation test mode:** Laravel PHP has `DatabaseTruncation` beside `RefreshDatabase`; Laravel Rust only wraps each test in one uncommitted transaction, so locking and concurrency can't be tested.
* **`refresh_database` for every connection:** other connections to the same database (our `read_only`) aren't pointed at the test copy (`refresh.rs:74-80`).

Other repos:

* **`ivanfuhr/laravel-rust-typegen`:** support `laravel-rust` 0.2 (one line; drafted in the spike).
* **`rivervo/laravel-passkey`:** none needed. The throttle is a config setting (`passkeys.throttle`, default `throttle:6,1`), so we raise it ourselves; the `i64` user key matches Postgres `bigint`.

Proposals beyond PHP parity (no precedent, so build in the app first, then the maintainer offers working code upstream; may land better as a separate crate):

* **Magic links:** signed-URL sign-in. Not in Laravel PHP core either.
* **Revoke all sessions without a password:** Laravel PHP's `logoutOtherDevices` needs the password, which passwordless (passkey/magic-link) users don't have. Frame it as a Laravel-style API, not a Better Auth port.

Not upstream: checking models against the database. Eloquent doesn't do this either (PHP uses the separate `barryvdh/laravel-ide-helper`), so keep it as a test in our repo or a separate crate.

## Decisions

* **Switch all at once:** build the whole app on this branch and replace the current app when every feature is there. No gradual migration, because there are no users.
* **Tickets stay local:** the build's slices are markdown issues in this branch, not GitHub issues.
* **No data to move:** the site isn't live, so the new database starts fresh and its schema is designed the Laravel way.
* **Server-side rendering kept:** Inertia SSR with a Node process alongside the app.
* **Builder:** Devin builds the port from the spec. It has never seen this project, so the spec and its docs must be fully explicit.
* **Time travellers:** the same app with a new backbone, written as if it had been Laravel Rust from the start. Domain rules carry over; everything technical (ADRs, AGENTS.md, layout) is rewritten in place to match, not superseded.
* **Public API:** Laravel's default `routing.api(..)` group, so `thepadb.org/api/v1/...`. `api.thepadb.org` goes; nobody uses it.
* **Eloquent for everything:** Laravel Rust's models and query builder throughout, including saves (an explicit save function using `db::transaction` + `lock_for_update`). Every roadblock is a candidate upstream PR; that's part of the point of adopting a new framework. See `docs/research/laravel-rust-orm-fit.md`.
* **Layout:** the Laravel Rust scaffold's layout at the repo root (`src/`, `src/routes/`, `database/migrations/`, `resources/js/`), as the spike uses. The first slice adds it beside the old `apps/`, later slices pull old code across as needed, and the last slice deletes `apps/` and `packages/`.
* **The Laravel way first, PR second:** where Laravel PHP lacks a feature too, build it the Laravel way and propose the feature upstream separately; never block on it.
  * Enums: `enumeration(..)` (text + CHECK) with `#[derive(Enum)]`. Propose native Postgres enums upstream.
  * Multi-column keys: `id` key + unique index on `(park_id, position)`. Propose on #499.
  * Contributor onboarding: one conditional update on the user's row that only matches a user not yet onboarded; refused when it changes no row (ADR 0013).
  * `superseded_fields`: `Json<Vec<String>>` column.
  * Model vs schema check: a test in our repo now. Propose sqlx-style compile-checked queries upstream later (precedent in Rust, not Laravel PHP).
* **When:** superseded by the Plan above: port now, from `a9e6cfc`. The parity checklist is generated from that commit.
* **No surprise tickets:** a spike proves every unknown before the spec is written. Run it now against 0.2 (worktree `.claude/worktrees/laravel-rust-prototype`, local branch `prototype/laravel-rust`), re-run against the latest release at handoff. Checks: Inertia SSR page in Compose; Park model (enumeration, UUIDv7, JSON list, history `id` + unique, save with transaction + lock + Revision); passkey sign-in with autofill; magic link over SMTP (forked transport) to Mailpit; `/api/v1` on the read-only role with `laravel-openapi`; typegen forked to 0.2; locked migrate-on-start with two instances; model-vs-schema test.
* **Deploy:** one image, two Dokploy services: the app and the Inertia SSR process.
* **Tests:** Laravel Rust HTTP tests replace the axum/sqlx tests; Vitest and Playwright + axe stay. Each ticket ports its existing test cases one for one.
* **OpenAPI:** `laravel-openapi` (Scramble port), replacing utoipa. **Page types:** `laravel-rust-typegen`, after a PR adding 0.2 support (use our fork via `[patch]` until merged). Fallbacks: utoipa, hand-written types. See `docs/research/laravel-rust-openapi-typegen.md`.
* **Upstream gaps:** fill a gap in the app through Laravel Rust's public API where possible, as a small stand-in shaped like the upstream feature (SMTP transport, `migrate:isolated`), deleted once a release has it. Fork only what the app can't do (`INERTIA_SSR_URL`, `refresh_database`, truncation mode when first needed, typegen 0.2, `laravel-passkey`'s fixes), via Cargo `[patch]` pinned to a commit, one branch per fix. Every fix is the smallest change in the style of the code around it; its PR description follows the repo's `CONTRIBUTING.md` or template, else our usual style. Upstream PRs are optional, opened by the maintainer by hand; nothing waits for them (ADR 0022).
* **Accounts:** one `users` table; a Contributor is a user who finished Onboarding. Internal `bigint` `id` (for `laravel-passkey`) plus public UUIDv7 `public_id`. `padb_read` is granted only `users`' public columns by name. Deletion anonymises the row in place (ADR 0021).
* **Two database roles kept:** a read/write role for the app and a read-only role for the public API. Laravel Rust supports named connections with their own credentials (`docs/database.md:971`) and `db::using_connection` runs a whole future on one (`docs/database.md:901`), so API-group middleware can run every `/api` request on the read-only connection. Local, no upstream change needed.

* **Auth: Laravel Rust's native auth, not Better Auth.** Drops the Node auth service and the JWT bridge; fits "as if built in Laravel from the start". better-auth-rs ruled out.
  * Passkeys: community package `rivervo/laravel-passkey` (Rust port of first-party PHP `laravel/passkeys`), with first-party JS client `@laravel/passkeys`. Vetted 2026-12-04, verdict "use with caveats":
    * Good: same 7 routes as PHP so `@laravel/passkeys` works unchanged (per README and tests); crypto delegated to `webauthn-rs-core`; ~26 end-to-end tests with real signatures (replay, ownership, throttling); confirm step sets `password_confirmed_at`; MIT.
    * Caveats: 2 days old, 2 authors, 0 stars, 67 downloads; tests run on SQLite only; no autofill/conditional UI; user verification and resident key hard-coded to "required"; needs `laravel-rust` 0.2.
    * Postgres: all 27 tests pass on Postgres 17 with a one-line test-harness change (`TEST_DATABASE_URL`); see `docs/research/laravel-passkey-postgres.md`. PR candidate: that change plus a SQLite + Postgres CI matrix.
    * Code review (`docs/research/laravel-passkey-review.md`, key lines spot-checked): ceremony sound, checks delegated to `webauthn-rs-core`, no `unsafe`/TODOs/request-path unwraps. Session ID: `auth.login` regenerates it (`laravel-rust-http` 0.2.0 `src/auth/guard.rs:617,690`), so no fixation issue. Fix: user-handle secret falls back to `APP_KEY` then empty string (`config.rs:130-135`); options route throttled 6/min (`provider.rs:170`), too low for autofill page loads. Low: no server-side challenge expiry, login and confirm share a challenge key, delete unthrottled.
    * Autofill: already works end to end. Server returns empty `allowCredentials`; `@laravel/passkeys` 0.4.1 supports it via `usePasskeyVerify({ autofill: true })`. Our side: `autocomplete="username webauthn"` plus one option. Only gap is the throttle above. PR candidate (S): docs + test for autofill, and a separate throttle for the options route.
    * Before shipping: pin with an exact `=x.y.z` (our convention for all deps), read `src/` (challenge storage, user handle, unwraps), run its tests against Postgres, try autofill. Fix it through our fork (Postgres tests, autofill docs and test, options throttle, any integer user key).
  * Magic links: our own, `url::temporary_signed_route` + `auth.login`.
  * Sign out everywhere: our own `session_version` on the user, checked by middleware.
  * Recent sign-in check before account deletion: `signed_in_at` in the session; re-confirm by passkey, password or fresh magic link.

## Open questions

None left from grilling (2026-12-06). Settled by the spike or at handoff:

* `laravel-rust` 0.2.0 recheck: `docs/research/laravel-rust-0.2-recheck.md`. `migrations!` must be declared at module level. Recheck the latest release at handoff.
* Parity checklist: generated from the finished `main` at handoff.
* Upstream proposals to raise (not blocking): native Postgres enums, composite keys (#499), column types in model metadata, `JsonSchema` for `Uuid`.

## Spike results (2026-12-08)

Every check passed; nothing blocks the port. Code and findings: branch `prototype/laravel-rust`, `SPIKE.md`. Decisions it settled:

* **Table names:** plural, by Laravel convention (`parks`, `revisions`).
* **SSR:** fork Laravel Rust via `[patch]` with the `INERTIA_SSR_URL` PR, so app and SSR are two separate Dokploy services. The SSR bundle needs `ssr.noExternal: true`; the image needs `ca-certificates`.
* **Lint and format:** Biome, replacing the starter kit's `vp check`. Vite Plus stays for `vp build` and `vp test`. A deliberate exception to the time-traveller principle.
* **API docs:** `/docs/api` public in production.
* **Page props and API responses:** dedicated view structs (Laravel's API Resource pattern), never models.
* **`users.id`:** `i64` (`bigint`), required by `laravel-passkey`. Public IDs stay UUIDv7 (ADR 0008).
* **Passkey autofill:** `usePasskeyVerify({ autofill: true })` with `autocomplete="username webauthn"`; raise `passkeys.throttle`.
* **`cn`:** keep the npm package `cn` (exact pin), as today.
