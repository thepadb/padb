# Laravel Rust: OpenAPI and TypeScript type generation

Researched 2026-12-05. Read-only; nothing was built or run against PADB. Sources are crates.io API, GitHub API, the crates' published tarballs and the local `laravel-rust-*-0.2.0` sources under `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`.

## Verdicts

* `laravel-openapi`: **use with caveats**, only if we want Scramble-style docs. It does not give us utoipa's compile-checked, derive-driven spec, and PADB already has a utoipa spec feeding a generated client.
* `laravel-rust-typegen`: **avoid for now**. Its latest release (0.2.0) depends on `laravel-rust = "0.1"`, which cannot resolve alongside 0.2.0.
* Recommended baseline: `utoipa` on handlers (needs a small spike, see below) plus `openapi-typescript` from the spec for API types; hand-written (or `schemars`-derived) types for Inertia page props until typegen catches up.

## 1. `laravel-openapi` (Scramble port)

| Item | Finding | Source |
|---|---|---|
| Version | 0.2.0 (4 releases: 0.1.0 to 0.2.0) | https://crates.io/api/v1/crates/laravel-openapi |
| Licence | MIT (AGPL-3.0 compatible) | https://crates.io/api/v1/crates/laravel-openapi ; `LICENSE.md` in repo https://github.com/rivervo/laravel-openapi |
| Authors | Published by Azer Mammadov (`Energon7`); repo owned by org `rivervo` ("community port by Rivervo") | https://crates.io/api/v1/crates/laravel-openapi/versions ; https://api.github.com/repos/rivervo/laravel-openapi |
| Age | Created 2026-12-02, so 3 days old at time of research | crates.io API `created_at` |
| Downloads | 84 total (12 for 0.2.0) | crates.io API |
| Stars | 0 stars, 0 forks, 0 open issues | https://api.github.com/repos/rivervo/laravel-openapi |
| Last commit | 2026-12-04 "Require laravel-rust 0.2; release 0.2.0" | https://api.github.com/repos/rivervo/laravel-openapi/commits |
| Laravel Rust support | `laravel-rust = "0.2"` (normal and dev), so works with 0.2.0. 0.1.x of the crate is for laravel-rust 0.1 | https://raw.githubusercontent.com/rivervo/laravel-openapi/main/Cargo.toml (lines 15, 22); CHANGELOG 0.2.0 entry |
| MSRV | Rust 1.99, edition 2024 (same as laravel-rust 0.2.0, `laravel-rust-0.2.0/Cargo.toml:14`) | crates.io API |
| Size | About 1,260 lines of Rust | crates.io API `linecounts` |
| Tests | Roughly 22 tests: 22 in `tests/` (commands 5, generator 9, http 8) plus about 7 inline in `src/`. No coverage figure published; no coverage tooling seen | https://api.github.com/repos/rivervo/laravel-openapi/contents/tests ; counted from tarball |

How it works (README: https://github.com/rivervo/laravel-openapi/blob/main/README.md):

* No macros or build step. A service provider (`OpenApiServiceProvider`) builds an OpenAPI 3.1.2 document at runtime from the route table.
* Served at `/docs/api.json` and `/docs/api` (Stoplight Elements UI); exported with `laravel openapi:export` (alias `scramble:export`), which can write to a file or stdout.
* Inferred: routes, methods, path params (always `string`), operation ID and tag from the handler path, security from middleware, servers.
* Declared by hand, per handler, in the provider: `.operation(users::store, |op| op.body::<T>().response::<U>(201))`. Types need `schemars::JsonSchema`.
* Needs `laravel_openapi::remember_routes(&app)` in `main`, because 0.2.0 does not pass the route table to handlers.

Gaps (from the README "Not yet ported"):

* Unlike Scramble, nothing is inferred from handler signatures or validation rules; every body, query and response type is declared by hand and can drift from the handler.
* No automatic 401/403/404/422 responses, no pagination responses, no Scalar UI, no custom extensions, no multi-API.
* Docs are open in the `local` environment only unless a `viewApiDocs` gate is set.
* Path params are untyped strings unless `path::<T>()` is used.
* Very new, one maintainer, no adoption signal.
* Uses `schemars` 1.x, not utoipa's schema model, so it would replace (not extend) our utoipa setup, and our existing `ToSchema` derives would not be reused.

## 2. `laravel-rust-typegen` (Wayfinder-like)

| Item | Finding | Source |
|---|---|---|
| Version | 0.2.0 (also 0.1.0); companion `laravel-rust-typegen-macros` 0.2.0 | https://crates.io/api/v1/crates/laravel-rust-typegen |
| Licence | MIT | crates.io API; https://github.com/ivanfuhr/laravel-rust-typegen/blob/main/LICENSE |
| Authors | Ivan Luis Fuhr (`ivanfuhr`) | `authors` in `Cargo.toml:17` of the 0.2.0 tarball; crates.io API |
| Age | Created 2026-12-02 (3 days) | crates.io API |
| Downloads | 11 total (8 for 0.2.0) | crates.io API |
| Stars | 0 stars; 1 open issue (a dependabot `@types/node` bump) | https://api.github.com/repos/ivanfuhr/laravel-rust-typegen |
| Last commit | 2026-12-02 "Note the README's unofficial status and fill its gaps (#7)"; nothing since | https://api.github.com/repos/ivanfuhr/laravel-rust-typegen/commits |
| Laravel Rust support | **`laravel-rust = "0.1"` with `features = ["inertia"]`** (`Cargo.toml:54-57` of the 0.2.0 tarball; https://crates.io/api/v1/crates/laravel-rust-typegen/0.2.0/dependencies). Caret `0.1` excludes 0.2.0, so it will not build against laravel-rust 0.2.0 unless the author bumps it. The crate's own "0.2.0" is its own version, not the framework's. |
| Tests | 9 integration tests (`tests/generate.rs` 5, `tests/manifest.rs` 4) plus a CI workflow; no coverage figure | tarball; repo has `.github` |
| Extra deps | `oxc_parser` 0.161 (parses every generated file), `schemars` 1.x, `inventory` | crates.io dependencies endpoint |

How it works (README: https://github.com/ivanfuhr/laravel-rust-typegen/blob/main/README.md):

* Derive macros `Page`, `SharedProps`, `Export`, `BroadcastEvent`, plus `typegen::models!` and `typegen::channels!`, register `schemars` schemas via `inventory`.
* CLI/command `laravel typegen:generate` (with `--check` for CI and `--manifest`) writes `types.ts`, `routes/**`, `runtime.ts`, `pages.ts`, `enums.ts`, `broadcast.ts` under `resources/js/generated`.
* Regenerates in the background on server start in `local`; run it before `vite build` in production.
* Route functions return `{ url, method }` and accept models (route-model binding aware), as Wayfinder does.

Gaps:

* Version-incompatible with laravel-rust 0.2.0 (above). Not verified by building; based on the manifest.
* Generic types cannot be derived; `Option<T>` is `T | null`; channel patterns are read from `Debug` output (README "Notes").
* Targets Inertia pages and routes, not the request/response bodies of a public JSON API.
* Unofficial, 3 days old, single maintainer, no follow-up since release.

## 3. Built into Laravel Rust 0.2.0?

* No. A search of `laravel-rust-0.2.0` docs and README, and `laravel-rust-http-0.2.0/src`, found no OpenAPI, Swagger, utoipa, Wayfinder or Ziggy support. The only TypeScript mentions are the starter kit (React, TypeScript, Tailwind, Vite Plus: `laravel-rust-0.2.0/docs/installation.md:78`, `docs/inertia.md:71`) and typing broadcast payloads by hand (`docs/broadcasting.md:319`).
* Licence of the framework: MIT (`laravel-rust-0.2.0/Cargo.toml:46`).
* `laravel-openapi`'s README confirms the framework gives the route table to console commands but not handlers.

## 4. Can `utoipa` attributes sit on Laravel Rust handlers?

Likely yes, but not verified by compiling.

* Handlers are plain `async fn`s (`laravel-rust-0.2.0/docs/handlers.md:1-40`). The `Handler` trait is implemented for ordinary functions and closures (`laravel-rust-http-0.2.0/src/routing/handler.rs:74-91`), built on `axum::extract` (`handler.rs:3-4`; `axum` is a dependency, `laravel-rust-http-0.2.0/Cargo.toml:107`).
* `RouteHandler` is blanket-implemented for any `FnOnce` (`handler.rs:16-18`) and identifies a route by `type_name` (`handler.rs:56`), so a sibling struct generated by `#[utoipa::path]` should not interfere.
* `#[utoipa::path]` leaves the function in place and generates a sibling marker type; it does not inspect extractors, so `Valid<T>`, model-bound arguments and the like are not understood. Request and response bodies, params and security would be declared in the attribute, as in the current axum API.
* Laravel's `#[laravel::input]` derives `Deserialize` and `Validate` (`laravel-rust-http-macros-0.2.0/src/lib.rs:56`); we would add `ToSchema` ourselves, and validation rules would not appear in the spec.
* The route table is built in Laravel's own router, so utoipa's `OpenApi` derive would be a separate list of `paths(...)`, with no automatic check that it matches the routes.
* Recommended spike before committing: compile one handler with `#[utoipa::path]` and `#[laravel::input]` plus `ToSchema`, serve the spec from a route, and run `openapi-typescript` on it.

## 5. Comparison

| Concern | `laravel-openapi` | `utoipa` (current stack) | Hand-written TS |
|---|---|---|---|
| Spec source | Runtime from routes plus hand-declared types (`schemars`) | Attributes and derives, compile-checked | None |
| Request/response inference | None | None (declared) | N/A |
| Matches existing PADB pipeline | No: replaces utoipa and its `ToSchema` derives | Yes | No |
| Maturity | 3 days, 0 stars | Mature (PADB already uses 6.0.0, `apps/api/Cargo.toml:19`) | N/A |
| Compat with laravel-rust 0.2.0 | Yes | Probably (spike needed) | Yes |

For Inertia props and routes, `laravel-rust-typegen` is the only generator found, but it cannot be used with 0.2.0 today. Options: wait for a release on laravel-rust 0.2, fork and bump the dependency (the 0.2 `inertia` API may have changed, so effort is unknown), or hand-write types. The PADB site is TanStack Start rather than Inertia, so typegen's Inertia-specific parts would not apply if we keep that split.

## Unverified

* No code from either crate was compiled or run.
* Coverage was not measured; test counts come from `#[test]` greps.
* The typegen/laravel-rust 0.2.0 incompatibility is inferred from the semver requirement.
* utoipa-on-Laravel-handlers is reasoned from source, not built.
