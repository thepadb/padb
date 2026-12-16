#!/usr/bin/env bash
# Asks Dokploy to deploy the checked-out commit of <branch>, through the webhook in WEBHOOK_URL,
# which the calling job sets from its environment's DOKPLOY_STAGING_WEBHOOK_URL or DOKPLOY_PRODUCTION_WEBHOOK_URL.
# Dokploy deploys a Git-sourced service only when a push payload names the branch it is set to deploy,
# and answers anything else with a 301, so the step fails unless Dokploy answers 2xx.
set -euo pipefail

branch=${1:?Usage: dokploy-deploy.sh <branch>}
: "${WEBHOOK_URL:?Set WEBHOOK_URL}"

body=$(jq --null-input \
    --arg ref "refs/heads/$branch" \
    --arg id "$(git rev-parse HEAD)" \
    --arg message "$(git log -1 --format=%s)" \
    '{ref: $ref, head_commit: {id: $id, message: $message}}')

# The logs are public: curl's own errors would name the webhook's host, and Dokploy's
# error answers can carry internal details, so only Dokploy's `message` is printed.
response=$(mktemp)
status=$(curl --silent --output "$response" --write-out '%{http_code}' \
    --max-time 60 \
    --request POST \
    --header 'Content-Type: application/json' \
    --header 'X-GitHub-Event: push' \
    --data "$body" \
    "$WEBHOOK_URL") || {
    echo "::error::Couldn't reach Dokploy (curl exit $?), so nothing was deployed" >&2
    exit 1
}
echo "Dokploy: $(jq --raw-output '.message // "no message"' "$response" 2>/dev/null || echo "unreadable answer")"

if [[ $status != 2* ]]; then
    echo "::error::Dokploy answered $status for branch $branch, so nothing was deployed" >&2
    exit 1
fi
