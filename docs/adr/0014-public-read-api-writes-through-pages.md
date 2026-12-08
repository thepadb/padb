# The public API is read-only; writes go through the site's pages

The app serves the public API from Laravel's API route group (`src/routes/api.rs`) on the site's own host, under `/api/v1` (e.g. `https://thepadb.org/api/v1/parks`). It is stateless and read-only, and every request to it runs on the read-only database connection (ADR 0020), so a bug in it can never write. Only the public API is in the published OpenAPI docs (ADR 0025).

Every write is a form on one of the site's pages, posted to a web route (`src/routes/web.rs`) behind the session, CSRF protection and a signed-in, onboarded Contributor (ADR 0013); there is no write API, so other apps cannot write, and Contributors edit through the site. Saves no person makes, such as imports and seeding, are made as the system Contributor by console commands that call the same save functions in-process (ADR 0024); they have no route, so they cannot be reached over HTTP.

The public API is versioned in the path (`/api/v1/...`); a breaking change goes to `/api/v2` while `/api/v1` keeps running for a published period. Lists use cursor pagination (`?after=<cursor>&limit=50`, each response returning the next cursor), not page numbers, so pages stay stable while edits land and deep pages cost the same as the first. Reads need no key, with per-IP rate limits; an optional free key gives higher limits and lets us contact or block heavy users.

We chose this over a single public API with documented writes because a read-only public surface is simpler to secure, rate-limit and support. We chose Laravel's default API path on the site's host over a separate host for the API because it is one app with one address, and nothing needs the API elsewhere.
