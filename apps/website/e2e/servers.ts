// Ports of their own, never reused, so tests always run against this checkout's code and not a
// `just website` or `just api` left running from another worktree.
// The website by name, not address: browsers allow passkeys only on a domain, and `localhost` is one they trust over
// plain HTTP
export const websiteUrl = 'http://localhost:3199';
export const apiUrl = 'http://127.0.0.1:3198';
export const internalApiUrl = 'http://127.0.0.1:3197';
/** The website again, with sign-ups closed. */
export const closedWebsiteUrl = 'http://127.0.0.1:3196';
/** Mailpit's API, which catches the website's emails (compose.yaml). */
export const mailpitUrl = `http://127.0.0.1:${process.env.MAILPIT_PORT ?? '8025'}`;

/** A database of its own, emptied by `just test-e2e` before each run, so tests never touch dev data. */
export const databaseUrl = `postgres://padb_api:padb@localhost:${process.env.DB_PORT ?? '55432'}/padb_e2e`;

/** The same database as the website's role, for Better Auth's tables in the auth schema. See ADR 0020 */
export const authDatabaseUrl = `postgres://padb_website:padb@localhost:${process.env.DB_PORT ?? '55432'}/padb_e2e`;
