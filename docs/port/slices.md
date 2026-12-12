# Working a slice

The port is built in tracer-bullet slices, #162 to #173, children of #159. Each covers the whole stack for one piece of behaviour: migration, model, page, `/api/v1` endpoint, console command and ported tests. Work them in order: each is blocked by the slices it builds on. Deleted at Finalise with the rest of `docs/port/`.

## 1. Pick the slice

```sh
gh api repos/thepadb/padb/issues/159/sub_issues --jq '.[] | "\(.number) \(.state) \(.title)"'
gh api repos/thepadb/padb/issues/<n>/dependencies/blocked_by --jq '.[] | "\(.number) \(.state)"'
```

Take the first open slice whose blockers are all closed. Read its issue in full (`gh api repos/thepadb/padb/issues/<n> --jq .body`), then its parent #159 and the spec #157, which hold the decisions every slice shares.

## 2. Make its worktree

```sh
git fetch origin
git worktree add --no-track -b <n>-<slug> .claude/worktrees/<n> origin/laravel-rust
cd .claude/worktrees/<n>
```

The branch is `<n>-<slug>` (e.g. `165-park-reading`); the worktree is named by the number alone. `--no-track` keeps the branch from tracking `laravel-rust`, so a bare `git push` can't aim at it; push the branch the first time with `git push -u origin <n>-<slug>`. Never branch in the main checkout, which stays on `laravel-rust`, and never commit to `laravel-rust` or `main`.

## 3. Read its parity entries

The issue's "Owns:" line names the test files, or parts of them, the slice ports. Find each in [parity.md](parity.md), which lists every test at `a9e6cfc` by file. Where a file spans slices, port only the cases this slice makes work and leave the rest to the slice that owns them.

For each entry, read the old test at the freeze commit (`git show a9e6cfc:apps/api/tests/parks.rs`), and the code it tests, and try the behaviour in the [old app](old-app.md) when the test leaves you unsure. The test names say what must stay true; the old code only shows one way it was done.

## 4. Port the tests first

Write each ported test before the code that makes it pass, one for one: the same behaviour through the new seam. A test exercises behaviour through the highest seam a user or client touches, and never reaches into internals.

* **HTTP tests** (the main seam), in `tests/`: Laravel Rust's `#[laravel::test]` against the whole app with `refresh_database`, which gives each test its own copy of the database. They cover Inertia pages (`assert_inertia()` on the page name and props), forms and redirects, auth flows, and `/api/v1` JSON. Check the read-only role's restrictions separately against Postgres (ADR 0020). They replace the old API's sqlx and axum tests and the website's server functions. The test client starts each request with an empty cookie jar, so carry a session with `with_cookies_from(&response)`. Prior art: the spike's `spike/tests/` (park page, sign-in link, park save, API).
* **Browser tests**, in `e2e/`: Playwright with axe against the built app with SSR, Postgres and Mailpit, porting the old specs and their helpers (seeding, mail, accounts, servers) one for one. Passkeys use a CDP virtual authenticator, as `spike/spike-e2e/passkeys.mjs` does.
* **Vitest**, beside the code in `resources/js/`: pure client-side logic stays in TypeScript with its tests. A rule the server must enforce moves to Rust, and its cases become HTTP tests.
* **The schema test** (from #163): every model's table, columns and nullability against the database. A slice that adds a model adds it there.
* **Locks and concurrency** (ADR 0016): `refresh_database` wraps each test in one uncommitted transaction. Use a dedicated disposable database for tests that need to commit or observe concurrent transactions.
* **Mail:** HTTP tests assert on the log or array mailer; Playwright reads Mailpit.

## 5. Build until they pass

Follow AGENTS.md, the ADRs and the design guide. Copy components and client code from `a9e6cfc` (`git show a9e6cfc:apps/website/src/components/<file>`), not from `apps/` on this branch. When Laravel Rust lacks something, see [upstream.md](upstream.md): fill a gap in the app through Laravel Rust's public API where you can, adapt the app where you can't, and never block on upstream.

## 6. Tick the parity checklist

In [parity.md](parity.md), tick each test the slice ports (`* [ ]` becomes `* [x]`), or strike it through with the reason when it no longer applies, saying why or where the behaviour went (these are examples):

```md
* [x] a_profile_gives_the_username_when_they_joined_and_their_role
* [ ] ~~the_api_role_cannot_read_the_auth_schema~~ Better Auth only: the read-only role's refusal of `users` is tested in `tests/<file>.rs`
* [ ] ~~bans_made_before_it_are_by_the_system_contributor~~ data migration: fresh schema
```

The port is finished when every box is ticked or struck through.

## 7. Update the docs it touches

Docs describe the Laravel Rust app as if it had always been one: AGENTS.md (commands, layout), the design guide (paths, components), README.md, the ADRs and GLOSSARY.md. Bring a domain doc up to date with `a9e6cfc` where the slice ports behaviour it describes (see the [port guide](README.md)). Don't mention the old app outside `docs/port/`.

## 8. Check, commit and open the PR

Run every check AGENTS.md lists: `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo run -- typegen:generate --check`, Biome, the TypeScript check, Vitest, and Playwright with axe. Then:

* Commit as `<n>: <summary under 80 chars>`, with a normal body.
* Push the branch (`git push -u origin <n>-<slug>` the first time), and open a PR **against `laravel-rust`**, titled `<n>: <title>`, its body including `Closes #<n>` and the slice's acceptance criteria as a test plan.
* Merge by rebase only.
* After it merges, check the issue closed. `laravel-rust` is the default branch during the port, so `Closes #<n>` should close it; only if it is still open, close it by hand: `gh api -X PATCH repos/thepadb/padb/issues/<n> -f state=closed`, after commenting which PR finished it.

## 9. Remove the worktree

`just cleanup` checks for commits missing from `origin/main`, which is frozen, so it refuses slice branches. Remove a merged slice's by hand, from the main checkout:

```sh
git fetch origin
git cherry origin/laravel-rust <n>-<slug>   # no line starting with + means every commit is on laravel-rust
git worktree remove .claude/worktrees/<n>
git branch -D <n>-<slug>
```

If its Compose services are still running, `docker compose down --volumes` inside the worktree first.
