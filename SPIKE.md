# Laravel Rust 0.2.0 spike: findings

**Verdict: every check passes.** Nothing blocks the port. What it found, by kind:

* **Upstream PRs, Laravel PHP parity:** SMTP transport (#500, draft in `spike/src/mail/mod.rs`); `migrate --isolated` (draft as `migrate:isolated`); `INERTIA_SSR_URL`; a truncation test mode (concurrency can't be tested under `refresh_database`); `refresh_database` putting other connections on the same database onto the test copy.
* **Upstream PRs, community packages:** `laravel-rust-typegen`: bump to 0.2 (one line, diff in `spike/`). `laravel-passkey`: accept a `u64` user key; a looser throttle for the options routes (6/min confirmed to break autofill).
* **Proposals (no parity):** native Postgres enums; composite keys (#499); column types in model metadata, for compile-checked schemas.
* **Spec decisions surfaced:**
  * plural table names
  * view structs for page props and API Resources (`Uuid` has no `JsonSchema`)
  * Vite Plus (`vp check`) vs Biome
  * the `cn` alias
  * whether `/docs/api` is public
  * the read-only connection in tests
  * the passkey redirect
  * the recent sign-in middleware for passkey management
  * Dokploy `network_mode` vs one container for SSR
* **Corrections to earlier research:** autofill is `usePasskeyVerify({ autofill: true })`, not `mediation`; `laravel-passkey` needs an `i64` user key.


PROTOTYPE branch `prototype/laravel-rust`. Throwaway app in `spike/`; run `docker compose -f spike/compose.yml up -d`, then `cargo test` in `spike/`.

## 1. Models and the save path: PASS

* Schema builder: `uuid` primary keys, `foreign_uuid`, `enumeration` (text + CHECK named `{table}_{column}_check`), `jsonb` with a JSON default, nullable `date`, composite `unique([..])`, simple `check(..)`. Regex/`btrim`/`jsonb_typeof` checks need raw `tx.query("ALTER TABLE .. ADD CONSTRAINT ..").statement()`.
* Models: `Uuid` keys are v7 on create; `#[derive(Enum)]` enums; `serde_json::Value` and `Json<Vec<String>>` columns; `Option<Date>`.
* Save: `db::transaction` + `Model::query().lock_for_update().first()` + `create!` + `update!` commits together and rolls back when a CHECK fails (`tests/park_save.rs`). Postgres log confirms `... for update` is sent.
* Gap: tests run in one uncommitted transaction (`docs/testing.md:769`) and there's no truncation mode, so concurrency can't be tested. Laravel PHP has `DatabaseTruncation`/`DatabaseMigrations`: **upstream PR candidate (parity)**.
* Naming: Laravel convention is plural tables (`parks`, `revisions`, `park_names`). Spec decision: rename tables to convention.
* Domain question for the spec: the glossary's Contributor is an account after Onboarding. Spike keeps `users` (auth) + `contributors` (username, role), as today.

## 7. Model vs schema test: PASS (names and nullability only)

* `tests/models_match_schema.rs`: reads `M::META.table` and `M::META.columns` (public, `laravel-rust-database` `src/model/mod.rs:155-197`) and compares with `information_schema.columns`. Catches a missing column, nullable-vs-`Option` mismatches and NOT NULL columns the model can't fill. Verified it fails on a bogus field.
* Gap: `Meta` carries no column types, so type mismatches (e.g. `i32` vs `bigint`) surface only at runtime. The upstream compile-checked proposal would close it.

## 2. Inertia page with SSR and shadcn on Base UI: PASS (Docker part in check 8)

* `GET /parks/{park}` binds the Park by UUID and renders `Parks/Show` (`tests/park_page.rs` uses `assert_inertia()`).
* SSR: `npm run build:ssr` + `node bootstrap/ssr/app.js` (port 13714) + `INERTIA_SSR=true`: the `<h1>` and the shadcn `<button>` arrive in the HTML. With the SSR server down the page still answers 200 and renders in the browser.
* Titles: set on the server with `head::merge(Head::new().title(..))`, not Inertia's `<Head>` (`docs/head.md:73`); renders `Alton Towers · Laravel`. Spec: configure the title template and default meta in `with_head`.
* shadcn: copying our `components.json` (style `base-nova`, css `resources/css/app.css`) and `shadcn add button` works, but the CLI skipped installing `@base-ui/react`, `class-variance-authority`, `clsx` and `tailwind-merge`, so add them by hand. It wrote `import { cn } from "cn"` because our current app aliases a `cn` package; the port must recreate that alias or switch to `@/lib/utils`. `@/*` already maps to `resources/js/*`.
* Tooling decision for the spec: the scaffold lints and formats with Vite Plus (`vp check`), not Biome. Time-traveller answer is probably `vp check`; AGENTS.md says Biome.

## 4. Public API on the read-only role, with OpenAPI: PASS (one test gap)

* `routing.api` puts routes under `/api`; a `prefix("/v1")` group gives `/api/v1/parks/{park}`.
* Read-only role: a `read_only` connection (`DB_READ_ONLY_URL`, `src/config/database.rs`) and API-group middleware `db::using_connection("read_only", next.run(request))`. Running app: the read works, a write answers 500 with `permission denied for table parks (Connection: read_only)`, the pool connects as `padb_read`, and `padb_read` can't read `users`.
* Grants: the role is created outside migrations (as `db/roles.sql` does today); a migration grants `SELECT` on published tables only, guarded by `IF EXISTS`. Spec: list the published tables explicitly per migration.
* Test gap: under `refresh_database`, only the default connection points at the test's database copy; other connections keep their configured database (`laravel-rust-database` `src/db/migrations/refresh.rs:74-80`). So feature tests can't go through `read_only` and see their rows. Options: in tests point `read_only` at the default connection (middleware still exercised, enforcement not), plus a smoke check against the running app. **Upstream PR candidate:** map connections that share the default's database onto the test copy.
* `laravel-openapi` 0.2.0: provider + `remember_routes(&app)` in `main` + `api_path = "api/v1"`. `openapi:export` writes a 3.1 document with the operation, tag, path parameter, and a `ParkResource` schema whose descriptions come from doc comments. `JsonSchema` derives need `#[schemars(crate = "laravel_openapi::schemars")]`. Responses go on a Resource struct (`ParkResource`), not the model (`Uuid` has no `JsonSchema`); that's Laravel's API Resource pattern anyway. Closure routes are listed without detail, so API handlers must be named functions. Spec: the docs UI is `local`-only by default; decide whether `/docs/api` is public in production.

## 5. `laravel-rust-typegen` on 0.2.0: PASS with a one-line fork

* Fork: `crates/typegen/Cargo.toml` `laravel-rust = "0.1"` to `"=0.2.0"` (diff in `spike/typegen-laravel-rust-0.2.diff`). Builds, and its own suite passes (23 passed, 6 ignored upstream). **Upstream PR:** that bump (S). Until merged, `[patch.crates-io]` to our fork, pinned to a commit (the spike points at a local path).
* `#[derive(Serialize, JsonSchema, typegen::Page)] #[page("Parks/Show")]` on a props struct + `typegen::render(..)`; `typegen:generate` writes `resources/js/generated/{types,pages,enums,runtime}.ts` and `routes/` (Wayfinder-style `parks.show.url({ park })`).
* Guards: renaming a Rust prop makes `typegen:generate --check` fail ("out of date") and, once regenerated, `tsc` fails on the page. Spec: run `--check` in CI.
* Page props use view structs, not models: `laravel::str::Uuid` has no `JsonSchema`. Enums used in props need `schemars::JsonSchema` too.
* `schemars` must be the single version both `laravel-openapi` and typegen use (`=1.2.1` here).

## 3a. Magic links over SMTP: PASS

* SMTP transport (`spike/src/mail/mod.rs`, ~60 lines on `lettre` `=0.11.21`, rustls): implements `laravel::mail::Transport`, registered with `MailerConfig::custom("smtp")` + `app.mail().extend("smtp", ..)` (`docs/mail.md` "Writing a transport"). Supports `none`/`starttls`/`tls` and credentials. Real send to Mailpit: subject, from, HTML and text parts all arrive. **Upstream PR (#500):** move it into `laravel-rust-notifications` as a built-in `smtp` driver reading `MAIL_HOST`/`MAIL_PORT`/`MAIL_USERNAME`/`MAIL_PASSWORD`/`MAIL_ENCRYPTION`, as Laravel PHP does.
* Magic link (`spike/src/http/handlers/sign_in_link.rs`): `url::temporary_signed_route(show, 15.minutes(), token)` + `ValidateSignature`, made single-use by `cache::put`/`cache::pull` of a random token, then `auth.login`. Unknown emails get the same redirect and no mail. Tests (`tests/sign_in_link.rs`): signs in once, refused on reuse (403), tampered link 403, no mail for unknown email. Also verified end to end against the running app with curl and Mailpit.
* Spec: the current app's sign-in-link page and its error states carry over; mail scanners that pre-fetch GET links would burn a single-use link, as today, so keep whatever the current app does about that.
* Tests: the test client starts each request with an empty cookie jar; carry the session with `with_cookies_from(&response)` (`docs/testing.md:284`).
* CSRF: `PreventRequestForgery` accepted a same-origin POST from curl with `Origin` and `Sec-Fetch-Site` headers, no token needed.

## 3b. Passkeys with autofill: PASS (two package PRs)

* `laravel-passkey` `=0.2.0` + `@laravel/passkeys` `0.4.1`, verified in headless Chromium (Playwright `1.65.1`, CDP virtual authenticator, `spike/spike-e2e/passkeys.mjs`): signed in, registered a passkey (`GET /user/passkeys/options 200`, `POST /user/passkeys 200`, row in `passkeys`), signed out, then **focusing the `autocomplete="username webauthn"` field alone signed the user back in** (`GET /passkeys/login/options 200`, `POST /passkeys/login 200`, `/me` shows the user).
* Client API correction: autofill is `usePasskeyVerify({ autofill: true })` (or `Passkeys.autofill()`), not a `mediation` option. `usePasskeyRegister().register(name)` takes a string.
* Registration needs a recent password confirmation by default; `management_middleware(MiddlewareGroup::new())` removes it. The real app puts its recent sign-in check there.
* **PR (passkey package): key type.** `PasskeyAuthenticatable` requires `User::Id = i64`, but the Laravel Rust scaffold's `User` uses `u64`. Spike switched `User.id` to `i64`. PR: accept any integer key, or match the scaffold.
* **PR (passkey package): throttle.** Confirmed: one `throttle:6,1` budget; the 7th `GET /passkeys/login/options` in a minute answers 429, and a second run of the browser test failed early on registration. Autofill fetches options on every sign-in page load. PR: a separate, looser limit for the options routes.
* Default passkey login redirect is `/` (`PasskeysConfig.redirect`); set it to the intended page.

## 6. Migrations on start behind a lock: PASS (app-side command)

* Laravel Rust's documented way is `migrate --force` as a once-per-deploy step, run "from only one" server (`docs/deployment.md:126-134`); there's no `--isolated` and no public migrator API (#464).
* `migrate:isolated` (`spike/src/console/migrate_isolated.rs`): inside `db::transaction`, takes `pg_advisory_xact_lock(hashtext('padb:migrate'))`, then runs the same binary's `migrate --force` as a child (`tokio::process`). The container starts with `spike migrate:isolated && exec spike`.
* Race test with a 3-second migration: with the lock, the second instance waited ~3.2 s, then "No pending migrations found". Without it, both ran it and one failed (`duplicate key value violates unique constraint "pg_type_typname_nsp_index"`).
* **Upstream PR (parity):** `migrate --isolated` as in Laravel PHP, replacing this command.

## 8. One image, two services: PASS with one workaround

* `spike/Dockerfile`: Node stage builds assets and the SSR bundle; Rust stage `cargo build --release --locked`; runtime `node:22-bookworm-slim` + `ca-certificates` + binary + `public/`, `bootstrap/ssr/`, `resources/views/`, `storage/`. 437 MB. Starts with `spike migrate:isolated && exec spike`.
* `spike/compose.deploy.yml` (what Dokploy would run): `app` and `ssr` (`node bootstrap/ssr/app.js`) from the same image. From a clean database: migrations ran at boot behind the lock, `/parks/{park}` came back server-rendered (`data-server-rendered="true"`, title and `<h1>`), `/api/v1/parks/{park}` answered.
* **SSR address is fixed:** Laravel Rust 0.2 builds `HttpGateway::new()` (`laravel-rust-http` `src/inertia/mod.rs:981-986`), which is always `http://127.0.0.1:13714`, although the `inertia` crate has `.url()`. So the `ssr` service must share the app's network (`network_mode: "service:app"`). **Upstream PR (parity):** an `INERTIA_SSR_URL` setting like Laravel PHP's `inertia.ssr.url`. Until then, check Dokploy supports `network_mode: service:..`, or run both processes in one container.
* **SSR bundle needs its npm packages:** by default `bootstrap/ssr/app.js` imports `@inertiajs/react` etc. at runtime. `ssr: { noExternal: true }` in `vite.config.ts` bundles them, so the image needs no `node_modules`.
* **CA certificates required:** without `ca-certificates` the SSR HTTP client panics on its first request (`No CA certificates were loaded from the system`, `inertia-laravel-rust` `src/ssr.rs:245`). SMTP over TLS needs them too.
* Boot race: the app can start before Postgres accepts connections; use a healthcheck and `restart: unless-stopped`.
