# Parks & Attractions Database (PADB)

An open, community-edited database of parks, rides and attractions, with a public API.

> **Status:** early planning. Nothing is usable yet.

## Goals

* Structured data on parks, areas, rides, manufacturers, ride models and operators
* Full history: openings, closures, renames and rethemes
* Anyone can create an account and contribute edits
* A free public API for developers

## Stack (planned)

| Part     | Tech                                                      |
|----------|-----------------------------------------------------------|
| Website  | [TanStack Start](https://tanstack.com/start) (TypeScript) |
| API      | Rust                                                      |
| Database | PostgreSQL                                                |
| API docs | Generated from an OpenAPI spec, served by the API         |

## Repository layout (planned)

```
apps/
  api/        Rust API
  website/    TanStack Start site
packages/     Shared code (e.g. generated API client)
docs/         Project and agent docs
```

## Running locally

### Prerequisites

* [Rust](https://rustup.rs) (stable; `rust-toolchain.toml` pulls in clippy and rustfmt)
* [Node.js](https://nodejs.org) (version in `.node-version`) and [pnpm](https://pnpm.io/installation) (version pinned in `package.json`)
* [just](https://just.systems)
* [Docker](https://docs.docker.com/get-docker/) with Compose; on macOS without Docker Desktop: `brew install colima docker docker-compose` then `colima start --vm-type vz --vz-rosetta` (the PostGIS image is amd64-only)
* [sqlx-cli](https://crates.io/crates/sqlx-cli) for migrations: `cargo install sqlx-cli --no-default-features --features rustls,postgres`

### Commands

```sh
just install      # install JS dependencies and Playwright's Chromium
just serve        # start local Postgres (PostGIS image) on localhost:55432, and Mailpit on localhost:8025
just migrate      # apply database migrations
just prepare      # save the API's queries to .sqlx after changing any SQL
just dev          # run everything for local testing: `serve` and `migrate`, then the API and the website together
just api          # run the API: public on port 3000, internal on localhost:3001
just website      # run the website on localhost:3100
just generate     # regenerate packages/api-client from the running API's OpenAPI spec
just lint         # rustfmt, clippy, Biome and TypeScript
just format       # fix formatting
just test         # run all tests but the browser ones
just test-unit    # run the website's Vitest unit tests
just test-e2e     # run the website's Playwright and axe tests against their own API, website and database
just down         # stop local services
just docker-build # build the API and website images
just docker-up    # run both images against local Postgres
just docker-down  # stop the images and local Postgres
just cleanup 7    # delete a merged issue's worktree and branch
```

Both API ports answer `GET /health`. The public API serves its OpenAPI spec at `/openapi.json` and browsable docs at `/docs` (http://localhost:3000/docs). Writes go only to the internal API, and each needs an onboarded Contributor's token, which only the website makes (ADR 0013), so create and edit Parks on the website once signed in. To add data without signing in, save it as the system Contributor from the command line, which reads the body `POST /parks` takes: `echo '{"name_history":[{"name":"Alton Towers"}],"country":"GB"}' | cargo run -p padb-api -- system create-park`, or an array of them to save many at once. It doesn't migrate the database, so run the API once first (ADR 0017). The Park's page is then at `http://localhost:3100/parks/<id>`. Its name is the last entry of its Name History (ADR 0018), so rename it by adding an entry with `echo '{"name_history":[{"name":"Alton Towers"},{"name":"Alton Towers Resort","first_used":"1996"}]}' | cargo run -p padb-api -- system update-park <id>`, or change its country with `{"country":"IE"}`; fields left out keep their values, and a save that changes nothing is refused. Every Park is listed at http://localhost:3100/parks (`GET /v1/parks?country=GB&limit=50` on the API, paged with each response's `next` cursor as `?after=`). The website reads the public API at `API_URL` (default `http://localhost:3000`). Two clients are generated into `packages/api-client` by `just generate`, from the OpenAPI documents `padb-api openapi public` and `padb-api openapi internal` print: the public one, and the internal one, imported from `@padb/api-client/internal`. Neither port serves the internal document (ADR 0014). Rerun it after changing a route and commit the generated files; `just lint` fails while they are out of step. `packages/api-client` pins TypeScript 5 only for openapi-typescript, which needs the compiler API that TypeScript 7 dropped; the website typechecks on 7.

The API's SQL is checked at compile time against the database at `DATABASE_URL`, so run `just serve` and `just migrate` before building it. Tests (`just test`) create a fresh database per test from the same server. Set `PUBLIC_ADDR` (default `0.0.0.0:3000`) or `INTERNAL_ADDR` (default `127.0.0.1:3001`) to move them; keep the internal API off any public network (ADR 0014). `just` points `DATABASE_URL` at the local database from `compose.yaml`; set it yourself to use another. The database listens on 55432 rather than Postgres's usual 5432, so a Postgres installed on the host can't answer in its place; `just serve` refuses to start if one is already on that port. To use another port, set `DB_PORT` (e.g. `DB_PORT=55433 just serve`) and keep it set for later commands.

### Accounts

People sign up and sign in on the website with Better Auth, by password or a link emailed to them (`/sign-in-link`), or with a passkey once they have added one in settings (nobody signs up with one), and reset a forgotten password by email (`/forgot-password`), whose tables live in the database's `auth` schema (ADR 0013). The website applies their migrations when it starts, and won't start if they fail, as the API does its own. The API and the website connect as different Postgres roles (ADR 0020): `padb_api` owns everything but `auth` and is refused `auth`, and `padb_website` may use only `auth`. `db/roles.sql` creates both and hands `padb_api` anything the superuser made before, and `just serve` runs it every time, so an existing local database is converted on the next start. `just` sets `DATABASE_URL` to `padb_api` and `AUTH_DATABASE_URL` to `padb_website`.

Every email the website sends locally lands in Mailpit, at http://localhost:8025. `just website` opens sign-ups; set `SIGNUPS_OPEN=false` to see them closed. The website reads these settings, each required in production:

| Variable                                    | What it is                                                                    | Locally                                             |
|---------------------------------------------|-------------------------------------------------------------------------------|-----------------------------------------------------|
| `AUTH_DATABASE_URL`                         | Postgres, as the website's role                                               | `postgres://padb_website:padb@localhost:55432/padb` |
| `BETTER_AUTH_URL`                           | The website's own URL, used in emailed links                                  | `http://localhost:3100`                             |
| `BETTER_AUTH_SECRET`                        | A long random secret that signs sessions, e.g. from `openssl rand -base64 32` | a fixed local-only value                            |
| `SMTP_HOST`, `SMTP_PORT`                    | The SMTP server emails go through                                             | Mailpit, `localhost:1025`                           |
| `SMTP_USER`, `SMTP_PASSWORD`, `SMTP_SECURE` | Its credentials, and `true` for TLS from the start                            | unset                                               |
| `EMAIL_FROM`                                | Who emails come from, e.g. `PADB <noreply@thepadb.org>`                       | `PADB <noreply@localhost>`                          |
| `SIGNUPS_OPEN`                              | `true` to let new people sign up; anything else refuses them                  | `false`, or `true` under `just website`             |
| `PASSKEY_RP_ID`                             | The host passkeys belong to, so each environment offers only its own          | `BETTER_AUTH_URL`'s host, `localhost`               |

After their first sign-in, a person lands on the welcome page (`/welcome`) to choose a public username and accept the contributor terms (`/terms`), which creates their Contributor through the internal API; until then, every page leads there. The website reaches the internal API at `INTERNAL_API_URL` (default `http://localhost:3001`), only from server functions, sending a short-lived JWT from Better Auth's JWT plugin, whose keys it publishes at `/api/auth/jwks` (ADR 0013). The API checks each token against those keys, which it fetches and keeps for an hour, and reads these settings:

| Variable        | What it is                                                                   | Locally                                |
|-----------------|------------------------------------------------------------------------------|----------------------------------------|
| `AUTH_JWKS_URL` | The website's JWKS, over the private network; plain HTTP only                | `http://localhost:3100/api/auth/jwks`  |
| `AUTH_ISSUER`   | Who tokens must be issued by: the website's `BETTER_AUTH_URL`, exactly       | `http://localhost:3100`                |
| `AUTH_AUDIENCE` | Who tokens must be issued for; the website always uses `padb-internal-api`   | `padb-internal-api`                    |

`PASSKEY_RP_ID` is each environment's own host and nothing broader: `localhost` locally, `staging.thepadb.org` on staging and `thepadb.org` in production. A browser offers only passkeys made for the exact host a site asks for, so though `thepadb.org` is a parent of `staging.thepadb.org`, a passkey made on one is never offered on the other. Changing it later strands every passkey already made, so set it once.

The terms' version is in `apps/website/src/lib/terms.ts` and the API's `CURRENT_TERMS_VERSION`; changing the terms' words means changing both, or onboarding is refused.

Sign-ups stay closed on staging until review of Revisions exists (#29). A sign-in link signs in only an existing account, and an address with no account is sent nothing. However many places ask, one address is sent at most 5 sign-in links and 3 password resets an hour, counted in memory. Only the hash of each emailed link's token is stored. Repeated sign-ins, sign-in links and password resets from one address are rate limited, in memory, by the address in `X-Forwarded-For`. Better Auth trusts that header only when it holds a single address. Staging's DNS points straight at Dokploy's Traefik, which trusts no forwarded headers, so it replaces any `X-Forwarded-For` a client sent with the client's own address. Putting a CDN or another proxy in front would make it a list, and then needs Better Auth's `advanced.ipAddress.trustedProxies`.

The API's tests set up the roles as the superuser at `ADMIN_DATABASE_URL` (default `postgres://padb:padb@localhost:55432/padb`). `SMTP_PORT` and `MAILPIT_PORT` move Mailpit's SMTP and inbox ports for `just serve` and `just test-e2e`.

### Roles and bans

Until moderation has a UI, roles, review and bans are managed with `padb-api admin`, which finds a Contributor by username in any case and says what it changed, or that no Contributor has that username:

```sh
just set-role coaster_fan admin # give a role: contributor, trusted_contributor, moderator or admin
just promote coaster_fan        # pass them through review, so their saves go live rather than await review
just ban coaster_fan            # refuse their next write, with no new sign-in needed
just unban coaster_fan          # let them write again
```

A Contributor in review leaves it on the Accept that brings their Revisions Accepted (and not later Rejected), less those Rejected, except ones they Withdrew, to the API's `REVIEW_THRESHOLD` (default 10) (ADR 0013). Moderators and Admins can also promote a Contributor in review from the review page, and promote or Demote them through the internal API (`POST /contributors/{username}/promote` and `/demote`).

To make yourself an Admin locally, run `just dev`, sign up on the website, choose a username on the welcome page, then `just set-role <your username> admin`. Like `system`, these don't migrate the database, so run the API once first. A banned Contributor's saves are answered `403` with the code `banned`, and the website shows them that their account is banned from editing.

In production, run the same commands inside the API container, which already has `DATABASE_URL`: `docker exec <api container> padb-api admin ban coaster_fan` (find the container with `docker ps --filter name=api`). The image has no shell, so call `padb-api` directly.

### Images, staging and production

`apps/api/Dockerfile` and `apps/website/Dockerfile` build from the repo root and take all settings from environment variables: the API needs `DATABASE_URL` and applies migrations on start; the website needs `API_URL`, `INTERNAL_API_URL` and the account settings above, and the API the token settings. `just docker-up` runs them with the website on localhost:3100 and the public API on localhost:3000 (`WEBSITE_PORT` and `API_PORT` move them); the internal API is left on the Compose network, so reach it with `docker run --rm --network <project>_default curlimages/curl http://api:3001/health`. The API image builds with `SQLX_OFFLINE`, checking queries against `.sqlx`, which `just lint` keeps in step.

Staging needs these one-off steps before the first deploy with accounts, run as its Postgres superuser on its database:

1. Run `db/roles.sql` (`psql "<superuser URL>" -v ON_ERROR_STOP=1 -f db/roles.sql`). It creates `padb_api` and `padb_website`, gives `padb_api` the database and every existing table, and revokes everyone's access to `auth`, the API's included.
2. Give both roles real passwords: `ALTER ROLE padb_api PASSWORD '…'` and `ALTER ROLE padb_website PASSWORD '…'`.
3. Point the API's `DATABASE_URL` at `padb_api`.
4. Give the website `AUTH_DATABASE_URL` (as `padb_website`), `BETTER_AUTH_URL` (https://staging.thepadb.org), a new `BETTER_AUTH_SECRET`, the SMTP settings and `EMAIL_FROM`, `PASSKEY_RP_ID` (`staging.thepadb.org`), and leave `SIGNUPS_OPEN` unset.
5. Give the website `INTERNAL_API_URL`, the API's internal port on the private network (e.g. `http://api:3001`, using the API service's name there).
6. Give the API `AUTH_JWKS_URL`, the website on the private network (e.g. `http://website:3100/api/auth/jwks`), and `AUTH_ISSUER` (https://staging.thepadb.org, exactly as `BETTER_AUTH_URL`); leave `AUTH_AUDIENCE` unset.

Each push to `main` runs CI, pushes both images to GHCR as `ghcr.io/thepadb/padb-{api,website}` tagged `staging` and the commit SHA, then calls the Dokploy deploy webhook in the `DOKPLOY_WEBHOOK_URL` repository secret to deploy https://staging.thepadb.org.

To release to https://thepadb.org:

1. Tag a commit that is already on staging and push the tag: `git tag v1.2.0 <sha> && git push origin v1.2.0`. `.github/workflows/release.yml` stops if the commit has no images, i.e. it never reached staging.
2. Approve the run in the `production` environment (the run's page on GitHub, "Review deployments"). It then tags that commit's images `production` without rebuilding them and calls the webhook in the `production` environment's `DOKPLOY_PRODUCTION_WEBHOOK_URL` secret.
3. Once Dokploy has deployed, check https://thepadb.org; the footer's commit link names the tagged commit.

Production needs the same one-off steps as staging, with `thepadb.org` in place of `staging.thepadb.org`.

## Licensing

* **Code:** [AGPL-3.0](LICENSE). If you run a modified version as a service, you must publish your source.
* **Data:** [ODbL 1.0](DATA_LICENSE). If you use the data, you must credit PADB and share any improved database under the same licence.

## Contributing

See [CONTRIBUTING](https://github.com/thepadb/.github/blob/main/CONTRIBUTING.md).
