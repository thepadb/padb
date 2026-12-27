# A Contributor is a row in `users`; the public API sees only its public columns

One person is one row in `users`, Laravel Rust's auth table. It holds both sides of an account:

* **Private:** email, password hash, when the email was verified, and `session_version` (ADR 0013). Passkeys and sessions sit in their own tables beside it.
* **Public:** `public_id`, a UUIDv7 (ADR 0008), the username, role, join date and accepted terms. Profile responses expose only the username, join date and role.

`users.id` is a `bigint` (`i64` in Rust), because `laravel-passkey` needs an integer key. Domain tables point at it (`contributor_id`), as Laravel's `belongs_to` expects, but it never leaves the server: no page prop, API response, URL, log meant for others or Dump carries it. Everything public names a Contributor by `public_id` or username.

A Contributor is a user who has finished Onboarding (`terms_accepted_at` set). Before that, `username` and the terms columns are empty, and the user can do nothing but finish Onboarding or delete the account. Onboarding sets the username, join date and terms in one update that only matches a user not yet onboarded, so a second Onboarding, or one racing a deletion, changes nothing and is refused. Accepting a new version of the terms does not change the join date. The system Contributor is created with the database instead.

Deleting an account anonymises its row in place rather than deleting it, so the Revisions it authored stay published: the username becomes `deleted-` and the random end of its `public_id`, the email, password hash and verification are cleared, and its passkeys, API keys and sessions are deleted. With no email, password or passkey, nobody can sign in as it again. A user with no email is therefore the system Contributor or a deleted one. `email` is nullable for this; Postgres lets a unique column hold any number of nulls.

The public API never reads the private columns, enforced by Postgres, not convention: `padb_read` is granted `SELECT` on `users` column by column (`GRANT SELECT (public_id, username, ...) ON users`), never on the whole table, and nothing on passkeys or sessions (ADR 0020). A query that asks for a private column, `SELECT *` included, is refused, and the API's tests run as `padb_read`, so they catch one. Each migration that adds a public column grants it by name; a new column is private until one does. Code reading users for the public API names its columns.

We chose one table over separate `users` and `contributors` tables, joined by `user_id`, because one person is one thing: Laravel keeps a person's profile on `users`, one row needs no join and no lock to keep the two in step, and the privacy boundary is still enforced by Postgres through column grants.
