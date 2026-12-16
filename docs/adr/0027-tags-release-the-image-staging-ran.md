# Tags release the image staging ran

Each push to `main` builds one image, scans it, publishes it under the commit's SHA and as `staging`, and deploys it to staging. Pushing a `v*` tag releases to production: after a reviewer approves the run in GitHub's `production` environment, the release workflow re-tags the image staging built for that commit as `production` and asks Dokploy to deploy it. Nothing is rebuilt, so production runs the exact bytes staging ran. A tag on a commit staging never built fails rather than building one.

Both Dokploy services track `main`, so each has its own webhook secret: `DOKPLOY_STAGING_WEBHOOK_URL` for staging and `DOKPLOY_PRODUCTION_WEBHOOK_URL` for production, each in its GitHub environment. Neither name is a default, so a missing secret can never fall back to the other service's.

We chose tags over deploying every approved push to `main`, which rebuilds for production and makes each merge a pending release. We chose it over a separate branch for staging, which needs its own ruleset and keeping in step with `main`. Rolling back is re-running an older tag's release; its migrations stay applied, so they must remain backwards compatible (ADR 0017).
