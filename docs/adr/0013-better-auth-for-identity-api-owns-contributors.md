# Better Auth handles identity; the API owns Contributors

One account, stored as two linked rows. Better Auth runs in the website, in its own `auth` schema, and holds the private login details: email, password hash, passkeys and sessions. Sign-in is by email and password, magic link or passkey; there is no social sign-in. The API owns `contributor`: the public username, role, when the Contributor passed review, and bans. The `contributor` row is created at onboarding: after their first sign-in, a person chooses a public username and accepts the contributor terms, and the website creates it through the internal API (`POST /contributors`). This replaces a Better Auth hook creating it at sign-up, which would have had to invent a username, and could not record the terms being accepted.

The website sends the API a short-lived JWT from Better Auth's JWT plugin, made and sent only by server functions, so the browser never holds one; the API verifies its signature, expiry, issuer (the website's URL) and audience (`padb-internal-api`) against Better Auth's published keys (JWKS), which it fetches and keeps, and reads only the user ID from it. The token carries nothing else, so no private login detail travels to the API. Roles and bans are looked up in `contributor` on every write, so a ban takes effect immediately; only revoking a stolen session waits for its token to expire.

We chose this over storing roles and usernames in Better Auth's own user table because Rust would then depend on tables whose migrations Better Auth controls, and private login data would sit beside public data that Dumps publish. We chose it over writing auth in Rust because Better Auth already provides magic links and passkeys. This amends ADR 0001: the website owns accounts and sessions, the API owns everything else.

Leaving review is recorded, not calculated: `review_passed_at` is set when a Contributor reaches the Accepted threshold (counted from `revision` at that moment) or a Moderator promotes them, and cleared if they are returned to review, so changing the threshold never changes anyone's standing retroactively.

The accepted terms are recorded on `contributor` as `terms_accepted_at` and `terms_version`, set together; the API holds the current version and refuses onboarding with any other. Usernames are unique ignoring case.

The boundary between the two rows is enforced by Postgres, not convention: the API and the website connect as separate roles, and the API's cannot read `auth` (ADR 0020).
