# Porting PADB to Laravel Rust

PADB is being rebuilt as one Laravel Rust app that behaves exactly like the app at the freeze commit, `a9e6cfc` on `main`. This folder is the guide for whoever builds it. It assumes you have never seen the project. It is temporary: Finalise (#161) deletes `docs/port/` along with `apps/` and `packages/`.

* [Running the old app](old-app.md): the freeze commit, to compare behaviour.
* The old README, `git show a9e6cfc:README.md`: the reference for how the old app ran, its settings, accounts, roles and bans, and its staging and release steps.
* [Working a slice](slices.md): the steps for every slice, from worktree to closed issue.
* [Upstream releases and app workarounds](upstream.md): what to do when Laravel Rust lacks something.
* [Parity checklist](parity.md): every test at the freeze commit, ticked as slices port them.

## What the port is

Today's app is two apps: a TanStack Start website with Better Auth, and a separate Rust API (axum, sqlx, utoipa), joined by a JWT bridge and a private internal API. The port replaces both with one Laravel Rust app: Laravel Rust routes, Eloquent models, its own auth, React and shadcn/ui pages through Inertia with server-side rendering, and the public read API in the same app under `/api/v1`. Pages, URLs, domain rules and behaviour carry over unchanged. It switches all at once: the whole app is built on `laravel-rust` and replaces the old one when every feature is there, with no gradual migration, since nobody uses the old one yet. No new features or behaviour changes go in; the backlog (#111 onwards) is built after the port. The port is done when every test in [parity.md](parity.md) is ported and passing, or struck through with the reason.

**Time travellers:** write everything as if PADB had always been a Laravel Rust app. Domain rules carry over; everything technical (ADRs, AGENTS.md, the design guide, layout, tooling, tests) is rewritten in place to match, never superseded or kept beside the old version. The one deliberate exception is Biome (ADR 0023). This folder is the only place that talks about the old app.

## Read first, in this order

1. [AGENTS.md](../../AGENTS.md): the stack, layout, commands, exact pins and git workflow. It describes the finished Laravel Rust app.
2. [GLOSSARY.md](../../GLOSSARY.md): the domain's terms. Use them exactly, in code too.
3. [docs/adr/](../adr/): every decision. The technical ones are 0001, 0013, 0014, 0015, 0017, 0019 and 0020 to 0026.
4. [The design guide](../agents/design.md), before any UI work.
5. [LARAVEL-RUST.md](../../LARAVEL-RUST.md): the plan, every decision and its reasons, and the upstream PRs to make.
6. The spike, which proved every unknown before the port was planned: branch `prototype/laravel-rust`, its findings in `SPIKE.md` and a throwaway app in `spike/`. Read it without checking it out (`git fetch origin prototype/laravel-rust`, then `git show origin/prototype/laravel-rust:SPIKE.md`, `git ls-tree -r --name-only origin/prototype/laravel-rust spike`), or in a worktree of its own: `git worktree add --detach .claude/worktrees/spike origin/prototype/laravel-rust`, then `docker compose -f spike/compose.yml up -d` and `cargo test` in `spike/`. Its code is marked `PROTOTYPE`: copy its patterns, not its shortcuts.
7. The issues: the spec, #157; the port's parent, #159; and its slices, #162 to #173, each blocked by the one before it needs. Read a slice's issue, its parent and the spec before starting it.
8. [docs/research/](../research/), for background: how each piece of Laravel Rust was checked before choosing it.

## Where things stand

* `main` is frozen at `a9e6cfc`; nothing else is built until the port is done. `laravel-rust` is the default branch, and `staging.thepadb.org` deploys it. `thepadb.org` stays undeployed (404) until Finalise, and there is no other subdomain for the port. So there are no users or data to move: the new database starts fresh, its schema designed the Laravel way, and no password hashes or sessions need migrating.
* The repo merges by rebase only, and a ruleset on `laravel-rust` and `main` requires PRs and linear history and forbids force pushes and deletion. No approvals are required; required CI checks are added once the port has its own CI.
* The issues under #157, in order: this documentation (#158); the port itself (#159) with its slices; rewriting the open issues (#111 onwards) for the new stack, closing those the port makes pointless (#160); and Finalise (#161).
* `laravel-rust` was branched from `fc0aa3e`, 41 commits before the freeze. So `apps/` and `packages/` on this branch are older than the app you are porting: port from `a9e6cfc` (see [old-app.md](old-app.md)), never from `apps/` here.
* For the same reason, the domain docs on this branch (GLOSSARY.md and the ADRs) can lag `a9e6cfc`; for example, ADRs 0003, 0012 and 0013 there say more about Deletes, roles and the review threshold. Where they differ, `a9e6cfc`'s behaviour and tests are right. When a slice ports such behaviour, bring the doc on this branch up to date with it (`git show a9e6cfc:docs/adr/<file>`, by its name there; `git ls-tree --name-only a9e6cfc docs/adr/` lists them), written for the Laravel Rust app.
* The plan once said the slices would be markdown files in this branch ("Tickets stay local"); they are GitHub issues instead, #162 to #173.
* Laravel Rust moves fast (0.1.4 to 0.2.0 in four days). Before the first slice, check the latest release; if it is past 0.2.0, read its `docs/upgrade.md`, rerun the spike's checks against it (see [upstream.md](upstream.md)), and pin that release instead. In 0.2, `laravel::db::migrations!` must be declared at module level (`laravel::db::migrations!(fn migrations = "database/migrations");`, then `migrations()` in `src/app.rs`); `docs/research/laravel-rust-0.2-recheck.md` lists the rest of what 0.2 changed.

## The layout, beside the old one

The app uses the Laravel Rust scaffold's layout at the repo root (see AGENTS.md). `LARAVEL-RUST.md` names it with Laravel PHP's folders (`app/`, `routes/`); the Laravel Rust scaffold puts them in `src/` and `src/routes/`, as the spike does. Follow the scaffold.

#163 (Skeleton and shell), the first slice with app code, adds the app beside the old `apps/` and `packages/`, which stay until Finalise:

* The root `Cargo.toml` becomes the app's package and keeps `apps/api` as a workspace member, and the root `package.json` becomes the app's while `pnpm-workspace.yaml` keeps `apps/*` and `packages/*`, so the old stack still builds.
* The old stack's `just` recipes, CI workflows and Compose services keep working until Finalise; the new app adds its own beside them. AGENTS.md lists the new app's commands; #163 wraps them in `just` recipes.
* Later slices pull old code across as they need it (from `a9e6cfc`); Finalise deletes `apps/`, `packages/`, the old CI and the old recipes.

Where old pieces went:

| At `a9e6cfc` | In the Laravel Rust app |
| --- | --- |
| Public API routes (`apps/api`, `api.thepadb.org/v1/...`) | `src/routes/api.rs` and `src/http/handlers/api/`, at `thepadb.org/api/v1/...` (ADR 0014) |
| Internal API routes and the website's server functions | Web routes (`src/routes/web.rs`) and their handlers, posting from Inertia forms |
| Website routes (`apps/website/src/routes/`) | A route in `src/routes/web.rs` rendering a page in `resources/js/pages/` |
| Components and client logic (`apps/website/src/components`, `src/lib`) | `resources/js/components`, `resources/js/lib`; a rule the server must enforce moves to Rust |
| SQL migrations (`apps/api/migrations`) | Schema-builder migrations in `database/migrations/`, fresh, with plural table names (ADR 0024) |
| sqlx queries | Models and the query builder (ADR 0024) |
| `padb-api system` and `padb-api admin` | Console commands in `src/console/` |
| Better Auth, the JWT bridge, the `auth` schema | Laravel Rust's auth, `laravel-passkey` and our magic links, in `users` (ADR 0013, ADR 0021) |
| `contributors` | Public columns on `users`; a Contributor is a user who finished Onboarding (ADR 0021) |
| `padb_api` and `padb_website` roles | `padb_app` and the read-only `padb_read` (ADR 0020) |
| utoipa, `/openapi.json` and `/docs` | `laravel-openapi`, docs at `/docs/api` (ADR 0025) |
| `packages/api-client` | Gone; `laravel-rust-typegen` types the pages (ADR 0025) |
| sqlx and axum tests (`apps/api/tests`) | Laravel Rust HTTP tests in `tests/` |
| Playwright specs (`apps/website/e2e`) | `e2e/` |
| Two images, website and API | One image, two Dokploy services: app and SSR (ADR 0026) |

## Finalise

The last child of #157, #161: delete `apps/`, `packages/`, `docs/port/` and the old CI, fast-forward `main` to `laravel-rust`, make `main` the default branch again, switch the main checkout back to `main`, and deploy production. Anything in this folder that is still true after that belongs in AGENTS.md or an ADR before then.
