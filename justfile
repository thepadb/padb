# Local development database; matches compose.yml
# Not 5432, so a Postgres installed on the host never answers in its place
export DB_PORT := env("DB_PORT", "55432")

# Pinned by digest: a moved tag cannot change what scans the images
trivy := "aquasec/trivy:0.76.2@sha256:8f6bb947dbc528902e11f2f5be52f7b519f6a39d5d148f41166f2040499768fb"

[private]
default:
    @just --list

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
            docker compose --project-name "$project" -f "$root/compose.yml" down --volumes
            echo "Removed $project's containers and volumes"
        done
        git worktree remove "$root"
        echo "Removed $root"
    fi
    git branch -D "$branch"

# Fail if any image contains a secret; the images are public once pushed
[group("Docker")]
docker-scan *images="padb:local":
    for image in {{ images }}; do \
        docker run --rm -v /var/run/docker.sock:/var/run/docker.sock {{ trivy }} \
            image --quiet --scanners secret --exit-code 1 --image-src docker "$image" || exit 1; \
    done

# Install the JavaScript dependencies and the Chromium Playwright tests run in
[group("Setup")]
install:
    pnpm install
    pnpm exec playwright install chromium

# Start local Postgres and Mailpit in the background
[group("Development")]
up:
    #!/usr/bin/env bash
    set -euo pipefail
    # A host Postgres on the same port answers first, silently, so stop before it can.
    if command -v lsof >/dev/null && lsof -nP -iTCP:"$DB_PORT" -sTCP:LISTEN -Fc 2>/dev/null | grep -qx 'cpostgres'; then
        echo "A Postgres on this machine is already listening on port $DB_PORT."
        echo "Stop it, or pick a free port with DB_PORT, e.g. \`DB_PORT=55433 just up\`, and update both database URLs in .env."
        exit 1
    fi
    docker compose -f compose.yml up -d --wait

# Stop local Postgres and Mailpit, keeping their data
[group("Development")]
down:
    docker compose -f compose.yml down

# Run everything for local development: Postgres and Mailpit, migrations, then the app, its queue worker and Vite
[group("Development")]
dev: up
    laravel migrate
    just env pnpm run dev

# Format Rust and fix what Biome can
[group("Checks")]
format:
    cargo fmt
    pnpm exec biome check --write .

# Check formatting and lints, and that the generated TypeScript is current and type-checks
[group("Checks")]
lint:
    cargo fmt --check
    cargo clippy --all-targets --locked -- -D warnings
    pnpm exec biome check .
    just env pnpm run typecheck

# Run the Rust tests and Vitest; needs Postgres, so run `just up` first
[group("Checks")]
test:
    just env cargo test --locked
    pnpm exec vp test

# Run Playwright with axe against the built app and SSR, e.g. `just e2e e2e/parks.spec.ts`
[group("Checks")]
e2e *args: up
    pnpm exec playwright test {{ args }}

# Build the client assets and the SSR bundle
[group("Build")]
build:
    pnpm exec vp build
    pnpm exec vp build --ssr

# Run the built SSR server on port 13714
[group("Build")]
ssr:
    node bootstrap/ssr/app.js

# Build the deploy image as padb:local
[group("Docker")]
image:
    docker build -t padb:local .

# Run a command with .env loaded and the local database URLs as defaults
[private]
[positional-arguments]
env *command:
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ -f .env ]]; then
        set -a
        source .env
        set +a
    fi
    export DATABASE_URL="${DATABASE_URL:-postgres://padb_app:padb@127.0.0.1:$DB_PORT/padb}"
    export DB_READ_ONLY_URL="${DB_READ_ONLY_URL:-postgres://padb_read:padb@127.0.0.1:$DB_PORT/padb}"
    exec "$@"
