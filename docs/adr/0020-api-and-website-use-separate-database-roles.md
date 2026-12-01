# The API and the website connect as separate database roles

The API connects as `padb_api` and the website as `padb_website`, to the same database. `padb_website` owns the `auth` schema, where Better Auth keeps private login details (ADR 0013), and may use nothing else; `padb_api` owns the database and every other schema and has no access to `auth`. Nobody else has any either: `PUBLIC` is revoked on both `auth` and `public`. Neither role is a superuser, since a superuser ignores every grant. `db/roles.sql` sets this up, run by hand as the superuser once per deployed database and on every local start.

The website applies Better Auth's migrations to `auth` when it starts, before it serves a request, and fails to start if they fail, as the API does its own (ADR 0017). The same rule holds: a Better Auth upgrade whose migrations drop or rename a column waits until no running website reads it.

We chose separate roles over one shared role because ADR 0013 keeps private login data apart from what Dumps publish; with one role, a query or Dump in the API could read `auth` by mistake, and only a grant the database enforces makes that impossible. We chose one database with two schemas over two databases because local development, CI and staging then need only one Postgres, and the boundary is still enforced by Postgres rather than convention.
