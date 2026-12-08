# Running the old app

The port must behave exactly like the app at the freeze commit, `a9e6cfc` on `main`. When a slice's issue, a test name or a doc leaves you unsure what should happen, run the old app and try it. Deleted at Finalise with the rest of `docs/port/`.

Use `a9e6cfc`, not `apps/` on the `laravel-rust` branch, which is older (see the [port guide](README.md)).

## Read its code without running it

```sh
git fetch origin
git show a9e6cfc:apps/api/tests/parks.rs              # one file
git ls-tree -r --name-only a9e6cfc apps/website/e2e    # a folder's files
git grep -n 'terms_outdated' a9e6cfc -- apps/          # search
git show a9e6cfc:README.md                             # how to run it, its settings, roles and bans
```

## Run it

1. Install what it needs: [Rust](https://rustup.rs) (stable; `rust-toolchain.toml` adds clippy and rustfmt), [Node.js](https://nodejs.org) at the version in `.node-version`, [pnpm](https://pnpm.io/installation) at the version pinned in `package.json`, [just](https://just.systems), [Docker](https://docs.docker.com/get-docker/) with Compose, and sqlx-cli: `cargo install sqlx-cli --no-default-features --features rustls,postgres`. On macOS without Docker Desktop: `brew install colima docker docker-compose`, then `colima start --vm-type vz --vz-rosetta` (the PostGIS image is amd64-only).
2. Check it out in a worktree of its own, detached, so nothing can be committed to it by mistake. Its name isn't a number, so `just cleanup` never touches it:

   ```sh
   git worktree add --detach .claude/worktrees/a9e6cfc a9e6cfc
   cd .claude/worktrees/a9e6cfc
   ```

3. Install its dependencies, then run it:

   ```sh
   just install   # JS dependencies and Playwright's Chromium
   just dev       # Postgres and Mailpit, migrations, then the API and the website; Ctrl-C stops both
   ```

   * Website: http://localhost:3100
   * Public API: http://localhost:3000 (e.g. `/v1/parks`), with its OpenAPI docs at http://localhost:3000/docs
   * Internal API: http://127.0.0.1:3001, reached only by the website
   * Every email it sends: Mailpit at http://localhost:8025
   * Postgres: `localhost:55432`, database `padb`
4. Add data. Sign up on the website, open the verification email in Mailpit, sign in and choose a username on the welcome page, then make yourself an Admin:

   ```sh
   just set-role <your username> admin
   ```

   Add a Park without signing in, as the system Contributor:

   ```sh
   echo '{"name_history":[{"name":"Alton Towers"}],"country":"GB"}' | cargo run -p padb-api -- system create-park
   ```

   `just promote`, `just ban`, `just unban` and `just delete-park` manage Contributors and Parks; `just --list` lists every recipe.
5. Run its tests to see what they check:

   ```sh
   just test                                  # the API's Rust tests and the website's Vitest units
   just test-unit src/lib/status.test.ts      # one Vitest file
   just test-e2e e2e/parks.spec.ts            # Playwright and axe, on servers and a database of their own
   cargo test -p padb-api --test parks        # one Rust test file
   ```

6. Stop it with Ctrl-C, then `just down`. To remove it, run `docker compose down --volumes` inside it, then `git worktree remove .claude/worktrees/a9e6cfc` from the main checkout.

## If ports clash

The old app uses ports 3000, 3001, 3100, 55432 (Postgres), 1025 (Mailpit's SMTP) and 8025 (Mailpit's inbox), and its tests 3197 to 3199. If the new app's services hold any of them, stop those first (`docker compose down` in that checkout), or move the old app's: `DB_PORT=55433 SMTP_PORT=1026 MAILPIT_PORT=8026 just dev`, keeping the same variables set for every later `just` command in that shell. Each checkout's Compose project is named after its folder, so their databases never mix.
