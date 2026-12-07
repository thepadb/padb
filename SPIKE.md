# Laravel Rust 0.2.0 spike: findings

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
* shadcn: copying our `components.json` (style `base-nova`, css `resources/css/app.css`) and `shadcn add button` works, but run `shadcn init` (or add `resources/js/lib/utils.ts` and the deps) first; without it the CLI wrote `import { cn } from "cn"` and skipped dependencies. `@/*` already maps to `resources/js/*`.
* Tooling decision for the spec: the scaffold lints and formats with Vite Plus (`vp check`), not Biome. Time-traveller answer is probably `vp check`; AGENTS.md says Biome.
