# Rewriting PADB in Laravel Rust

Research note, 3 December 2026. Question: what would PADB look like if it had been built in Laravel Rust from the start, with React + shadcn/ui kept but routed by Laravel Rust, and the ORM allowed?

Sources are primary only: Laravel's blog and docs, the `laravel/rust-framework` and `laravel/rust` repos (framework read at commit [`ac8c82a`](https://github.com/laravel/rust-framework/tree/ac8c82a), the 0.1.6 tag line), crates.io, and this repo. `FW` below means `https://github.com/laravel/rust-framework/blob/ac8c82a/`. Anything not confirmed in a primary source is marked **Unconfirmed**.

## TL;DR

* **Do not rewrite yet.** Laravel Rust is a 3-day-old beta (0.1.x) whose minor versions may break the API, and it lacks three things PADB already relies on: passkeys, magic links and OpenAPI generation.
* **If and when you do:** one Laravel Rust binary replaces both apps. The internal API and Better Auth go; the public read API stays as `api.rs` routes at `/v1`; pages become Inertia React pages using the same shadcn/ui components.
* **ORM:** fine for plain reads and Contributors, but keep raw SQL (sqlx, which Laravel Rust is built on and re-exports) for Revisions, saves and anything with Postgres-specific types. The ORM checks columns against your Rust model, not against the database, so it does not replace sqlx's compile-time checks.

## 1. What Laravel Rust is

| Fact | Detail | Source |
|---|---|---|
| Release | First beta, 1 Dec 2026, announced by Taylor Otwell | [blog: Introducing Laravel Rust](https://laravel.com/blog/introducing-laravel-for-rust) |
| Status | Beta; "we plan to call it stable after about six to eight weeks of feedback"; "you'll hit rough edges" | [blog: Laravel Rust and Cloud](https://laravel.com/blog/laravel-rust-and-laravel-cloud-for-every-framework) |
| Version | Crate `laravel-rust` (lib name `laravel`) 0.1.6, published 3 Dec 2026; 0.1.0 was 29 Nov. Seven releases in five days | [crates.io API](https://crates.io/api/v1/crates/laravel-rust), `FW/Cargo.toml` |
| API stability | "Until 1.0, a new minor version, such as 0.2, may change the framework's public API" | `FW/UPGRADE.md` |
| Licence | MIT (workspace `license = "MIT"`, repo licence MIT) | `FW/Cargo.toml`, [repo](https://github.com/laravel/rust-framework) |
| AGPL fit | MIT is GPL-compatible, so fine under AGPL-3.0 (AGENTS.md licensing rule) | [FSF licence list (Expat)](https://www.gnu.org/licenses/license-list.html#Expat) |
| MSRV | Rust 1.99, edition 2024 | `FW/Cargo.toml` |
| Architecture | "built end-to-end on Axum and Tokio"; database layer "Built on SQLx" (sqlx 0.9, same as PADB); any Tower layer can be middleware | [intro blog](https://laravel.com/blog/introducing-laravel-for-rust), `FW/docs/database.md`, `FW/docs/middleware.md#tower-layers` |
| Shape | App compiles to one binary with migrations embedded; binary with no args serves HTTP, with args runs console commands | `FW/docs/deployment.md`, `FW/docs/console.md` |
| Skeleton | [`laravel/rust`](https://github.com/laravel/rust): Inertia v3 + React 19 + TypeScript + Tailwind v4 + Vite Plus, `src/routes/{web,api,channels}.rs`, `database/migrations/`, `resources/js/pages/`, ships `AGENTS.md` and agent skills | `laravel/rust` `package.json`, `AGENTS.md` |
| Maturity signals | Repo created 5 Oct 2026; ~880 stars and 362 open issues at time of reading | GitHub API |

**Features** ([intro blog](https://laravel.com/blog/introducing-laravel-for-rust), [docs index](https://laravel.com/rust/docs)): routing with route model binding and compile-checked `route!`/`redirect!`; typed validation (`#[laravel::input]`, `#[validate(...)]`, mandatory authorisation declaration per input struct); models with relations and eager loading (no lazy loading); schema builder and forward-only migrations; `db::query!` raw SQL; queues (database/Redis/SQS), scheduler, durable workflows; mail (Resend, SES, log); notifications; broadcasting with a Rust Reverb server; Inertia with SSR, deferred/live props; views/templates (minijinja); sessions, CSRF, cookies, encryption, hashing; session auth, password resets, email verification, social login (Google, GitHub, Microsoft); authorisation policies; rate limiting; cache; file storage (S3); search (database, Meilisearch, Typesense, Turbopuffer); feature flags; OpenTelemetry; isolated parallel tests with per-test database copies.

**Missing (relevant to PADB), confirmed by absence in docs and source at `ac8c82a`:**

* **Passkeys / WebAuthn:** no mention anywhere in docs or source; no issue filed.
* **Magic-link sign-in:** none; buildable from signed URLs (`FW/docs/urls.md#signed-urls`) plus `auth.login`.
* **OpenAPI generation:** none. An open issue ([#421](https://github.com/laravel/rust-framework/issues/421)) is from a third party trying to build it as a package and finding no public route-table access from handlers.
* **TypeScript types for Inertia props or routes:** none. The docs hand-write prop types in `.tsx` (`FW/docs/inertia.md#rendering-pages`); a proposal for TS route helpers was closed "not planned" ([#506](https://github.com/laravel/rust-framework/issues/506)).
* **Password hashing other than bcrypt:** bcrypt only; non-bcrypt hashes "never match" (`FW/docs/hashing.md`, `FW/crates/core/src/hash/tests.rs`).
* **Migration locking:** "`migrate` does not acquire a distributed lock" (`FW/docs/migrations.md`, line 237).
* **Spatial model types:** schema builder has `geometry`/`geography` columns (`FW/docs/schema.md`), but the model column-type table has no spatial type (`FW/docs/models.md`).

## 2. Mapping table

| PADB today | Laravel Rust equivalent | Gap / note |
|---|---|---|
| Two apps: `apps/api` (axum) + `apps/website` (TanStack Start) (ADR 0001) | One app: `src/routes/web.rs` (pages, sessions, CSRF) + `src/routes/api.rs` (stateless) | Fold in; see §3 |
| Public router, port 3000, `/v1/...` (ADR 0014) | `routing.api(...).api_prefix("/v1")`, plus `domain(...)` to pin it to `api.thepadb.org` (`FW/docs/routing.md`) | Same binary, same port as the site |
| Internal router, port 3001, JWT-protected writes | Disappears: writes become `web.rs` handlers behind `Authenticate` + session + CSRF | Removes JWKS/JWT code (`apps/api/src/auth.rs`) |
| `padb-api system` / `admin` CLIs | Console commands in `src/console/` (`FW/docs/console.md`) | Direct equivalent |
| sqlx `query!` (27 call sites), compile-checked against the DB | Models + query builder (checked against the model struct); `db::query!` (not checked: "a misspelled column is an error when the query runs", `FW/docs/database.md` l.202); native sqlx via `laravel::db::sqlx` (`#native-sqlx-access`) | Schema-checked SQL lost unless you add sqlx's `macros` feature yourself; see §6 |
| `.sqlx` offline query data, `SQLX_OFFLINE` in Docker | Not needed for ORM; still needed for any `sqlx::query!` kept | |
| 11 SQL migrations, sqlx migrator | Rust migration files in `database/migrations/`, schema builder or raw SQL (`tx.query(sql).statement()`), forward-only, transactional on Postgres (`FW/docs/migrations.md`) | Tracked in a `migrations` table, not `_sqlx_migrations`: needs a one-off bridge migration |
| Migrations applied on start with advisory lock (ADR 0017) | `./app migrate --force` as a deploy step; no lock, "run `migrate` from a single server" | ADR 0017's guarantee is lost unless you call the migrator from a boot hook with your own `pg_advisory_lock`. **Unconfirmed** whether a boot hook can run migrations |
| Postgres enums (`status`, `role`, `date_precision`, `record_type`) | `#[derive(Enum)]` stores by serde name; schema builder `enumeration` is "text restricted to the listed allowed values" (`FW/docs/schema.md` l.143) | **Unconfirmed** whether model enums bind to native `CREATE TYPE` enums; keep the raw SQL types and test |
| CHECK constraints (Partial Dates, review states) | `table.check(name, condition)` or raw SQL in migrations (`FW/docs/schema.md#check-constraints`) | Raw SQL easier for regex/`extract` checks |
| Composite PKs (`park_status_history (park_id, position)`) | `table.primary([...])` in schema; models document one `#[key]` field (`FW/docs/models.md`) | **Unconfirmed** composite keys on models; use raw SQL for history lists |
| UUIDv7 public IDs (ADR 0008) | `Uuid` key: "`create` generates a time-ordered version 7 UUID" (`FW/docs/models.md` l.147) | Direct fit |
| Partial Date (date + precision columns, ADR 0010) | `db::Embed` multi-column value object (`#[embed(prefix = "began")]`) | Embed maps `field_subfield`; `began_on`/`began_precision` fit if the struct fields are `on` and `precision`. **Unconfirmed** with a native enum precision |
| Typed JSONB `revision.changes` via `sqlx::types::Json<T>` (ADR 0012) | `Json<T>` / `#[derive(db::Json)]` columns (`FW/docs/models.md#json-columns`) | Fits |
| Transactions (save = record + Revision + Change in one tx, ADRs 0011, 0012) | `db::transaction(async \|tx\| ...)`; native sqlx inside via `tx.native()` (`FW/docs/database.md#transactions`) | Fits |
| Cursor pagination (ADR 0014) | `cursor_paginate(n)` with opaque cursor (`FW/docs/pagination.md#cursor-pagination`) | Response shape is Laravel's; check it matches the published `/v1` shape |
| PostGIS image, plain lat/lng for now (ADR 0015) | Unchanged; `geography` column type exists; no model type | Spatial reads via native sqlx |
| Full-text + `pg_trgm` search (ADR 0015) | `search` feature, `database` engine uses `LIKE` and full-text indexes (`FW/docs/search.md`) | No `pg_trgm` mention; keep raw SQL |
| utoipa OpenAPI, Scalar docs, public-only spec | None | Keep utoipa as hand annotations on handlers; **Unconfirmed** that `#[utoipa::path]` composes with Laravel handler signatures |
| `packages/api-client` (openapi-typescript + openapi-fetch) | Not needed by the site (Inertia props replace fetches); still publishable for third parties from the utoipa spec | Website type-safety moves from generated client to hand-written prop types; see §4 |
| TanStack Start routing, SSR, server functions (20) | Rust routes + `inertia::render("Parks/Show", props)`; SSR via a Node process `node bootstrap/ssr/app.js` (`FW/docs/inertia.md#server-side-rendering`) | Node still runs in production for SSR |
| Better Auth (email+password, magic link, passkeys, JWT plugin) | Session guard, bcrypt, password reset, email verification, social login (`FW/docs/authentication.md`) | Passkeys and magic links missing; see §5 |
| `auth` schema owned by `padb_website` role (ADR 0020) | Named extra connections in `src/config/database.rs`, `initialize("SET search_path ...")` (`FW/docs/database.md`) | Both credentials now live in one process; see §7 |
| Mail via nodemailer, Mailpit locally | Mailables; Resend, SES, `log` transports | "Laravel does not bundle an SMTP transport out of the box" (`FW/docs/mail.md` l.34): write a custom transport for Mailpit/SMTP |
| Rate limits per IP, optional API keys (ADR 0014) | `Throttle` middleware keyed by user or IP; `RequestGuard` for bearer keys (`FW/docs/rate-limiting.md`, `FW/docs/authentication.md#request-guards`) | Good fit |
| Dumps to object storage, Change Feed (ADR 0011) | Scheduler + queues + S3 disks; feed is ordinary handlers | No framework feature, no blocker |
| API tests: `sqlx::test`, in-process routers (18 files) | `#[laravel::test]`, `refresh_database` gives each test its own DB copy, `assert_inertia()` (`FW/docs/testing.md`) | Needs `CREATEDB` (already granted to `padb_api`, `db/roles.sql`) |
| Vitest units in `apps/website/src/lib` | Unchanged (pure TS) | Skeleton uses Vite Plus (`vp`); Vitest compatibility **Unconfirmed** |
| Playwright + axe e2e (20 files) | Unchanged in principle; `e2e/servers.ts` must start one binary (+ SSR + Vite) | |
| Biome | Skeleton uses `vp check` | Choose one |
| Docker images to GHCR, Dokploy (2 images) | One image: binary + `public/`, `resources/`, `storage/`, `bootstrap/ssr/`, Node for SSR (`FW/docs/deployment.md`) | Distroless `cc` base no longer enough with SSR |
| Commit link in footer (ADR 0011) | Shared Inertia prop from `HandleInertiaRequests::share` | Trivial |

## 3. API: fold in or keep separate?

A Laravel Rust app would not have a separate internal API: the framework's premise is that "Inertia lets you skip the API" (`FW/docs/inertia.md#introduction`). So:

* **Internal API (ADR 0014): fold in.** Every write becomes a `web.rs` handler with a `#[laravel::input]` struct (authorisation declared at compile time), a policy for roles/bans/terms/locks, and a redirect back. Saves no person makes stay as console commands calling the same save functions.
* **Public read API: keep as a product, in the same binary.** `routing.api(routes::api::routes).api_prefix("/v1")`, restricted to `api.thepadb.org` with `domain`, stateless, `Throttle` per IP, optional `RequestGuard` for free keys, `HandleCors`.
* **Keep it complete (ADR 0001's reason).** Today the site *must* use the public API, which keeps it exercised. In one app, page handlers could quietly read the database directly. Counter this with one read module per record type returning the same response structs, used by both the `/v1` handler (`Json(...)`) and the page handler (`inertia::render(...)`), plus tests asserting the page props equal the API response for the same record.
* **OpenAPI:** no framework support. Keep `utoipa` derives on the response structs (`ToSchema`, framework-agnostic) and annotate `api.rs` handlers; print the spec from a console command, as `padb-api openapi public` does now. Whether `#[utoipa::path]` sits cleanly on Laravel handlers is **unconfirmed**; worst case, describe paths by hand in an `OpenApi` derive.
* **Recommendation:** single app. A separate Laravel Rust API would mean keeping JWT plumbing and two auth systems, which is the opposite of what the framework offers. The public API's isolation becomes a routing and test concern instead of a process boundary.

## 4. Frontend: how React + shadcn pages are routed and rendered

* **Routing:** all URLs are Rust routes in `src/routes/web.rs`; handlers return `Page` via `inertia::render("Parks/Show", props! { park })`, resolved to `resources/js/pages/Parks/Show.tsx` (`FW/docs/inertia.md#rendering-pages`). Handler-less pages: `route.inertia("/terms", "Terms")`. Slugged URLs (`/parks/<id>-<slug>`, ADR 0008) are a route param parsed in the handler; route model binding by `route_key` won't strip the slug, so bind manually.
* **Root view:** `resources/views/app.html` with `{{ vite(...) }}`, `{{ inertia_head }}`, `{{ inertia }}` (`FW/docs/inertia.md#the-root-view`). Fontsource and `styles.css` tokens load via the Vite entry as now.
* **SSR:** off by default; `INERTIA_SSR=true`, `npm run build:ssr`, run `node bootstrap/ssr/app.js` next to the binary; falls back to client rendering if SSR fails (`FW/docs/inertia.md#server-side-rendering`). In dev, Vite renders on demand.
* **Type-safe props:** Rust side can pass `#[derive(Serialize)]` structs instead of `props!`. TS side: **no generation**; docs hand-write prop types. To keep today's guarantee ("changing an API response type must produce a type error where the website uses it", issue #1), add `ts-rs` or `specta` derives (new dependency, needs an issue per AGENTS.md) or reuse the openapi-typescript schema types for shared response structs. URLs in `.tsx` are strings ([#506](https://github.com/laravel/rust-framework/issues/506) closed not planned).
* **Forms and validation:** Inertia `<Form>` / `useForm` post to handlers; failed `Valid<T>` redirects back and fills `errors`; `invalid!(field => "...")` for domain refusals (`FW/docs/inertia.md#validation-errors`). `Sometimes<T>` distinguishes omitted from `null` for partial updates ([intro blog](https://laravel.com/blog/introducing-laravel-for-rust)). PADB's "work out changes, then apply" save flow (commit `895e373`) maps onto a handler that diffs and writes one Revision.
* **Auth state:** `HandleInertiaRequests::share` exposes `request.user()` (or a slim viewer struct: username, role, terms version) to every page (`FW/docs/inertia.md#shared-data`). `encrypt_history(true)` + `clear_history()` on sign-out.
* **shadcn/ui on Base UI (ADR 0019):** untouched. Components are copied React source; they move from `apps/website/src/components/ui` to `resources/js/components/ui`. TanStack Router `<Link>` becomes Inertia `<Link>`; the Base UI primitives don't care.

## 5. Auth: can Laravel Rust replace Better Auth?

| Better Auth feature used | Laravel Rust | Verdict |
|---|---|---|
| Email + password sign-up/in, verify email | `auth.attempt`, `create!` + `auth.login`, `RequireVerifiedEmail` (`FW/docs/authentication.md`, `verification.md`) | Yes |
| Password reset by email | `FW/docs/passwords.md` | Yes |
| Sign out everywhere | `update_password` fingerprint invalidates other sessions; no standalone "revoke all" without a password change (`#logging-out-other-devices`) | Partly; **unconfirmed** API to revoke all sessions without a password |
| Magic link | None; build with `url::temporary_signed_route` + `auth.login` | Build it |
| Passkeys | None | Build with `webauthn-rs` (MPL-2.0, AGPL-compatible; crates.io) - security-sensitive code PADB would own |
| `freshAge` check before account deletion (ADR 0013) | No equivalent documented; store sign-in time in the session | Build it |
| JWT plugin to the API | Not needed once folded in | Removed |
| Username login | `#[auth(username)]` | Not needed (email login) |

**Migrating existing users and sessions:**

* **Passwords:** Better Auth 1.7.29 hashes with scrypt (`apps/website/node_modules/better-auth/dist/crypto/password.mjs`); Laravel Rust checks bcrypt only. Copy `auth.user` + `auth.account` into a `users` table with a nullable `legacy_scrypt_hash`; in the login handler, use the documented "handle a failed login yourself" pattern: try `auth.validate`, else verify scrypt (`scrypt` crate), then store `hash::make(password)` and `auth.login` (`FW/docs/authentication.md#handling-a-failed-login-yourself`). Users who never sign in again keep only the scrypt hash; offer a password reset.
* **Passkeys:** credential IDs and public keys in `auth.passkey` are standard WebAuthn data; with the same RP ID they can be imported into a `webauthn-rs` store. **Unconfirmed** field-for-field compatibility.
* **Sessions:** not portable (different cookie, signing and storage). Everyone signs in once after cut-over; announce it.
* **`contributor` row (ADR 0013):** `contributor.auth_user_id` becomes a foreign key to `users.id` (or the two merge). Keeping them separate preserves ADR 0013/0011's rule that private login data never sits beside published data.

## 6. ORM

**Capabilities** (`FW/docs/models.md`, `model-relationships.md`, `database.md`):

* Relations: `belongs_to`, `has_many`, `belongs_to_many`, `has_many_through`, polymorphic; eager loading only, never lazy.
* Types: integers, decimals, `Timestamp`, civil dates, `Uuid` (v7 on create), `Json<T>`, `#[derive(Enum)]`, `db::Embed`, `Vector`, `Encrypted<T>`, `IpAddr`. No spatial type.
* Compile-time checks: `#[model]` generates typed column constants, so `Post::votes.eq("x")` and missing required fields in `create!` fail to compile. Checked against the **struct**, not the live schema (inferred: no DB introspection is described).
* Transactions: `db::transaction`, with native sqlx joining via `tx.native()`.
* Raw SQL: `db::query!` with `{var}` captured as bound params (injection-safe, **not** schema-checked); `db::raw!` inside filters; full native sqlx (`laravel::db::sqlx`).
* Framework sqlx is built without the `macros` feature (`FW/Cargo.toml` l.326); adding `sqlx = { version = "0.9", features = ["macros", ...] }` to the app should unify features and restore `query!`. **Unconfirmed**; also `query!` would need a native connection from `connection.acquire()`.

**Why PADB chose "sqlx, no ORM":** the decision arrived fully formed in the bootstrap commit `6137ede` (AGENTS.md and ADR 0015: "accessed from Rust through sqlx with compile-checked SQL and sqlx migrations; no ORM"). No issue, commit or ADR records a longer argument (searched `git log --grep` for orm/sqlx/diesel/seaorm and `gh issue list --search`). The stated reason is **compile-checked SQL**; supporting reasons visible in other ADRs:

* ADR 0012 wants current tables where "reads, filters and constraints are plain SQL", typed JSONB read "through sqlx's `Json<T>`".
* The schema leans on Postgres specifics an ORM abstracts poorly: native enum types, regex and `extract` CHECKs, composite keys, `pg_trgm`, PostGIS (ADRs 0010, 0012, 0015).
* Integrity lives in the database, tested directly (issue #1's "second seam").

**Does it still hold?** Partly.

* The compile-checked reason **holds**: Laravel Rust's ORM checks code against models, not the database, and its raw SQL is unchecked. A model that drifts from a migration compiles and fails at runtime.
* The "Postgres-first" reasons **hold** for Revisions, saves, Status/Name History, locks, search and spatial work.
* The reasons **weaken** for simple record reads, Contributors, sessions and anything the framework itself owns (queues, cache, users): there the ORM is cheaper than hand SQL and is what a Laravel Rust app would naturally use.
* Recommended split: models for `contributor`, `park`, `area` reads and framework tables; raw SQL (preferably schema-checked sqlx) for the save path, Revisions, Change Feed, history lists and anything PostGIS. Record this in a new ADR superseding ADR 0015's "no ORM" clause.

## 7. ADRs affected

| ADR | Effect |
|---|---|
| 0001 Single repo, API owns data | **Superseded**: one app; replace with "public API is the read contract; pages use the same read module" |
| 0002 AGPL code, ODbL data | Untouched (MIT dependency is compatible) |
| 0003-0010 domain rules (merge, retheme, subtypes, ride models, districts, UUIDv7, resorts, Partial Dates) | Untouched; 0008 is natively supported; 0010 maps to `db::Embed` or stays raw SQL |
| 0011 Publishing, dumps, Change Feed | Untouched in substance; mechanics move to scheduler/queues |
| 0012 Revisions log | Amended only in wording ("typed in Rust, read through `Json<T>`" stays true via `db::Json`) |
| 0013 Better Auth, API owns Contributors | **Superseded**: Laravel Rust session auth plus self-built passkeys and magic links; Contributor stays separate from `users` |
| 0014 Public read / private write | **Amended**: writes move to web routes behind sessions; public `/v1` unchanged; two ports become one |
| 0015 Postgres on PostGIS | **Amended**: drop "no ORM", keep Postgres, PostGIS image, FTS/`pg_trgm` |
| 0016 Locks | Untouched (enforced in save code / policies) |
| 0017 Migrations on start | **Superseded or amended**: Laravel's `migrate` has no lock; either a deploy-step `migrate --force` (ADR 0017 rejected this because Dokploy lacks a one-off hook) or a boot hook with our own advisory lock |
| 0018 Name History includes current name | Untouched |
| 0019 Tailwind + shadcn on Base UI | Untouched (paths move) |
| 0020 Separate DB roles | **Amended**: two connections in one process can keep the Postgres grants, but one process now holds both credentials, so the boundary protects against wrong queries, not a compromised app |

## 8. Risks, open questions, plan, recommendation

**Risks**

* Beta churn: seven releases in five days; 0.2 may break APIs (`FW/UPGRADE.md`).
* Auth regression: passkeys and magic links become PADB-owned security code; ADR 0013 chose Better Auth precisely "because Better Auth already provides magic links and passkeys".
* Loss of schema-checked SQL and of generated TS types between server and pages.
* Migrations without a lock vs ADR 0017's "just start the new image".
* Build time: "A cold build on Cloud takes a median of about three minutes" ([blog](https://laravel.com/blog/laravel-rust-and-laravel-cloud-for-every-framework)); MSRV 1.99.
* SSR still needs Node in production, so the "single binary" is binary + Node sidecar.
* Rewrite cost while the roadmap (Review, Rides, Resorts, Change Feed) is mid-flight (`../specs-to-write.md` outside the repo; issue #83 open).

**Open questions (unconfirmed)**

* Do model enums bind to native Postgres enum types? Composite-key models?
* Can a boot hook run migrations before the server listens?
* Does `#[utoipa::path]` work on Laravel handlers?
* Revoke-all-sessions without a password change?
* Does Vitest run under Vite Plus?
* Effort of a custom SMTP transport, since none is bundled?
* Do Laravel's cursor pagination responses match the published `/v1` shape, or must `/v1` wrap them?

**Phased plan (no estimates)**

1. **Spike in `<issue>-prototype`:** skeleton app against a copy of the database; one Park page via Inertia with SSR and a shadcn component; `/v1/parks/{id}` with utoipa; one save through `db::transaction` writing Park + Revision + Change; a passkey sign-in with `webauthn-rs`. Answer the open questions.
2. **ADRs:** write the superseding/amending ADRs above before any port.
3. **Schema bridge:** port the 11 migrations as raw-SQL Rust migrations; a bridge that marks them run on existing databases; decide migrate-on-start.
4. **Domain and public API:** port read modules, save/Revision logic, `/v1` routes, console commands; port the 18 API test files to `#[laravel::test]`.
5. **Pages:** move routes and components into `resources/js/pages`, server functions into handlers and Inertia forms; shared props for viewer and commit link; Playwright + axe suite pointed at the new binary.
6. **Auth cut-over:** `users` table import with scrypt fallback, passkey import, magic links, fresh-session check, account deletion order (ADR 0013); forced re-sign-in announced.
7. **Deploy:** one image (binary + assets + Node SSR), GHCR, Dokploy, staging soak; retire `apps/api`, `apps/website`, `packages/api-client` (or keep the client only for third parties).

**Recommendation:** not now. Re-evaluate when Laravel Rust reaches its promised stable release and either ships passkeys/OpenAPI/TS types or the spike shows they bolt on cleanly. If PADB does move, do it as a single Laravel Rust app with the public `/v1` API kept as a first-class, tested contract, the ORM for simple records, and raw SQL for Revisions and Postgres-specific work. The biggest gain is deleting the internal API, JWT plumbing and Better Auth's separate process; the biggest losses are passkeys/magic links becoming home-grown and schema-checked SQL plus generated TS types no longer coming free.
