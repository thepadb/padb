# Local development database; matches compose.yaml
# Not 5432, so a Postgres installed on the host never answers in its place
export DB_PORT := env("DB_PORT", "55432")
# The API's role, never a superuser, so it can be refused the website's auth schema (db/roles.sql, ADR 0020)
export DATABASE_URL := env("DATABASE_URL", "postgres://padb_api:padb@localhost:" + DB_PORT + "/padb")
# Better Auth's tables in the same database, as the website's role, which may use only the auth schema
export AUTH_DATABASE_URL := env("AUTH_DATABASE_URL", "postgres://padb_website:padb@localhost:" + DB_PORT + "/padb")

# Pinned by digest: a moved tag cannot change what scans the images
trivy := "aquasec/trivy:0.76.2@sha256:8f6bb947dbc528902e11f2f5be52f7b519f6a39d5d148f41166f2040499768fb"

[private]
default:
    @just --list


##### Development #####

# Install dependencies, and the browser Playwright tests run in
[group("Development")]
install:
    pnpm install
    pnpm --filter @padb/website exec playwright install chromium

# Run everything for local testing: Postgres and Mailpit, migrations, then the API and the website; Ctrl-C stops both
[group("Development")]
dev: serve migrate
    #!/usr/bin/env bash
    # Ctrl-C stops both
    trap 'kill 0' EXIT
    just api &
    just website &
    wait

# Run the API: public on port 3000, internal on localhost:3001
[group("Development")]
api:
    cargo run -p padb-api

# Run the website on localhost:3100
[group("Development")]
website:
    SIGNUPS_OPEN="${SIGNUPS_OPEN:-true}" pnpm --filter @padb/website dev

# Regenerate both API clients from the OpenAPI documents the API binary prints; neither port serves the internal one (ADR 0014)
[group("Development")]
generate:
    #!/usr/bin/env bash
    set -euo pipefail
    specs=$(mktemp -d)
    trap 'rm -rf "$specs"' EXIT
    for doc in public internal; do
        cargo run --quiet -p padb-api -- openapi "$doc" > "$specs/$doc.json"
    done
    pnpm --filter @padb/api-client exec openapi-typescript "$specs/public.json" --output src/schema.gen.ts
    pnpm --filter @padb/api-client exec openapi-typescript "$specs/internal.json" --output src/internal.gen.ts

# Delete issue 7's worktree, its containers and volumes, and its branch with `just cleanup 7`, once its commits are all on origin/main; its prototype stays
[group("Development")]
cleanup issue:
    #!/usr/bin/env bash
    set -euo pipefail
    # `7` finds its only `7-*` branch, leaving `7-prototype` alone.
    branch=$(git branch --format='%(refname:short)' | grep -E '^{{issue}}-' | grep -v -- '-prototype$' || true)
    if [[ -z "$branch" ]]; then
        echo "Failed to find a branch for issue {{issue}}."
        exit 1
    fi
    if [[ $(grep -c . <<< "$branch") -gt 1 ]]; then
        echo "Several branches match issue {{issue}}:"
        echo "$branch"
        exit 1
    fi
    # Fetched, not pulled, so main's checkout is never touched, from whichever worktree it's run.
    git fetch --quiet origin main
    # Compares commits by patch, so rebase merges count and main can have moved on since.
    if git cherry origin/main "$branch" | grep -q '^+'; then
        echo "Keeping $branch: it has commits not on origin/main."
        exit 1
    fi
    root=$(git worktree list | awk '$1 ~ "/worktrees/{{issue}}$" {print $1}')
    if [[ -n "$root" ]]; then
        # Found by working directory, since a worktree's Compose project name can be anything
        projects=$(docker ps --all --filter "label=com.docker.compose.project.working_dir=$root" \
            --format '{{{{.Label "com.docker.compose.project"}}' | sort -u)
        for project in $projects; do
            docker compose --project-name "$project" down --volumes
            echo "Removed $project's containers and volumes"
        done
        git worktree remove "$root"
        echo "Removed $root"
    fi
    git branch -D "$branch"



##### Database #####

# Start local Postgres in the background
[group("Database")]
serve:
    #!/usr/bin/env bash
    set -euo pipefail
    # A host Postgres on the same port answers first, silently, so stop before it can.
    if command -v lsof >/dev/null && lsof -nP -iTCP:"$DB_PORT" -sTCP:LISTEN -Fc 2>/dev/null | grep -qx 'cpostgres'; then
        echo "A Postgres on this machine is already listening on port $DB_PORT."
        echo "Stop it, or pick a free port for PADB's database with DB_PORT, e.g. \`DB_PORT=55433 just serve\`, and keep it set for later commands."
        exit 1
    fi
    docker compose up -d --wait
    # Every start, as it changes nothing once done
    docker compose exec -T db psql --username padb --dbname padb --quiet -v ON_ERROR_STOP=1 < db/roles.sql

# Stop local services
[group("Database")]
down:
    docker compose down

# Save the API's queries to .sqlx so images build without a database (needs sqlx-cli)
[group("Database")]
prepare:
    cargo sqlx prepare --workspace

# Apply database migrations (needs sqlx-cli)
[group("Database")]
migrate:
    sqlx migrate run --source apps/api/migrations


##### Admin #####

# Give a Contributor a role: contributor, trusted_contributor, moderator or admin, e.g. `just set-role coaster_fan admin`
[group("Admin")]
set-role username role:
    cargo run --quiet -p padb-api -- admin set-role {{ quote(username) }} {{ quote(role) }}

# Pass a Contributor through review, so their saves go live rather than await review
[group("Admin")]
promote username:
    cargo run --quiet -p padb-api -- admin promote {{ quote(username) }}

# Ban a Contributor: their next write is refused, with no new sign-in needed
[group("Admin")]
ban username:
    cargo run --quiet -p padb-api -- admin ban {{ quote(username) }}

# Let a banned Contributor write again
[group("Admin")]
unban username:
    cargo run --quiet -p padb-api -- admin unban {{ quote(username) }}


##### Docker #####

# Build the API and website images
[group("Docker")]
docker-build:
    docker compose --profile app build

# Run both images against local Postgres: website on localhost:3100, API on localhost:3000
[group("Docker")]
docker-up: serve
    docker compose --profile app up -d --wait

# Stop the images and local Postgres
[group("Docker")]
docker-down:
    docker compose --profile app down

# Fail if any image contains a secret; the images are public once pushed
[group("Docker")]
docker-scan *images="ghcr.io/thepadb/padb-api:local ghcr.io/thepadb/padb-website:local":
    for image in {{ images }}; do \
        docker run --rm -v /var/run/docker.sock:/var/run/docker.sock {{ trivy }} \
            image --quiet --scanners secret --exit-code 1 --image-src docker "$image" || exit 1; \
    done


##### Checks #####

# Check formatting and lints
[group("Checks")]
lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo sqlx prepare --workspace --check
    # The generated clients match the API
    just generate
    git diff --exit-code -- packages/api-client/src
    pnpm lint
    pnpm -r --if-present typecheck

# Fix formatting and safe lint issues
[group("Checks")]
format:
    cargo fmt --all
    pnpm format

# Run all tests but the browser ones
[group("Checks")]
test:
    cargo test --locked -p padb-api
    pnpm -r --if-present test

# Run the website's unit tests with Vitest; pass a file to run only its tests
[group("Checks")]
test-unit *args:
    pnpm --filter @padb/website test {{ args }}

# Run the website's browser tests with Playwright and axe, against an API and website of their own on an emptied padb_e2e database
[group("Checks")]
test-e2e *args: serve
    docker compose exec -T db dropdb --username padb --if-exists --force padb_e2e
    docker compose exec -T db createdb --username padb padb_e2e
    docker compose exec -T db psql --username padb --dbname padb_e2e --quiet -v ON_ERROR_STOP=1 < db/roles.sql
    pnpm --filter @padb/website test:e2e {{ args }}


##### Laravel Rust #####

[group("Laravel Rust")]
laravel-install:
    pnpm install
    pnpm exec playwright install chromium

[group("Laravel Rust")]
laravel-up:
    docker compose -f compose.yml up -d --wait

[group("Laravel Rust")]
laravel-key:
    just laravel-env cargo run -- key:generate

[group("Laravel Rust")]
laravel-dev: laravel-up laravel-migrate
    just laravel-env pnpm run dev

[group("Laravel Rust")]
laravel-migrate:
    just laravel-env cargo run -- migrate

[group("Laravel Rust")]
laravel-list:
    just laravel-env cargo run -- list

[group("Laravel Rust")]
laravel-routes:
    just laravel-env cargo run -- route:list

[group("Laravel Rust")]
laravel-typegen:
    just laravel-env cargo run -- typegen:generate

[group("Laravel Rust")]
laravel-openapi:
    just laravel-env cargo run -- openapi:export

[group("Laravel Rust")]
laravel-lint:
    cargo fmt --check
    cargo clippy --all-targets --locked -- -D warnings
    pnpm exec biome check .
    just laravel-env pnpm run typecheck

[group("Laravel Rust")]
laravel-test:
    just laravel-env cargo test --locked
    pnpm exec vp test

[group("Laravel Rust")]
laravel-e2e *args: laravel-up
    pnpm exec playwright test {{ args }}

[group("Laravel Rust")]
laravel-build:
    pnpm exec vp build
    pnpm exec vp build --ssr

[group("Laravel Rust")]
laravel-ssr:
    node bootstrap/ssr/app.js

[group("Laravel Rust")]
laravel-image:
    docker build -t padb:local .

[private]
[positional-arguments]
laravel-env *command:
    #!/usr/bin/env bash
    set -euo pipefail
    unset DATABASE_URL
    if [[ -f .env ]]; then
        set -a
        source .env
        set +a
    fi
    export DATABASE_URL="${LARAVEL_DATABASE_URL:-${DATABASE_URL:-postgres://padb_app:padb@127.0.0.1:$DB_PORT/padb}}"
    export DB_READ_ONLY_URL="${DB_READ_ONLY_URL:-postgres://padb_read:padb@127.0.0.1:$DB_PORT/padb}"
    exec "$@"
