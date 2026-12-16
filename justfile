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
    if [[ -f .env ]]; then
        set -a
        source .env
        set +a
    fi
    export DATABASE_URL="${LARAVEL_DATABASE_URL:-${DATABASE_URL:-postgres://padb_app:padb@127.0.0.1:$DB_PORT/padb}}"
    export DB_READ_ONLY_URL="${DB_READ_ONLY_URL:-postgres://padb_read:padb@127.0.0.1:$DB_PORT/padb}"
    exec "$@"
