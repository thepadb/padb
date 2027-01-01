# Parks & Attractions Database (PADB)

An open, community-edited database of parks, rides and attractions, with a public API.

> **Status:** early development. Parks, Contributor accounts and Revision review are available; other record types are planned.

## Goals

* Structured data on parks, areas, rides, manufacturers, ride models and operators
* Full history: openings, closures, renames and rethemes
* Anyone can create an account and contribute edits
* A free public API for developers

## Stack

One [Laravel Rust](https://laravel.com/rust/docs) app serves the website, the public API and its console commands:

| Part     | Tech                                                                                 |
|----------|--------------------------------------------------------------------------------------|
| App      | Laravel Rust: routing, Eloquent models, migrations, auth, mail                       |
| Pages    | React and TypeScript through Inertia, rendered on the server; shadcn/ui and Tailwind |
| API      | Read-only, at `/api/v1`, with OpenAPI docs at `/docs/api`                            |
| Database | PostgreSQL, on the PostGIS image                                                     |

## Editing Parks

Onboarded Contributors can create Parks from **New Park**. On the Park sheet they can edit the Name, Country, Status, Areas, Name History and Status History. For historical dates, the picker saves just the year, month or day known. Saves from Contributors in Review stay Pending and do not change public data. Other saves take effect immediately and show up in the sheet's Revisions section and at `GET /api/v1/parks/{park}/revisions`. If someone else saves first, reload the Park before trying again.

For imports, pipe JSON into `laravel create-park` (one object or an array, each with `country` and `name_history`, and optionally `status_history` and `areas`) or `laravel update-park <id>` (only the fields to replace). Histories are saved in the order sent. When sending Areas, include the ID of each existing Area to keep; entries without IDs are added and existing Areas left out are removed. These commands save as the system Contributor and write the same Revisions as page saves. A batch is decoded before it writes anything; if an individual save is then refused, earlier successful saves stand.

## Review

**Your Revisions** in Settings lists your saves and their states, newest first. You can filter by state or by Park, and Withdraw a Pending Revision there. Trusted Contributors and above can open **Review** to see Pending, Recent and Rejected Revisions. Moderators and Admins can Accept another Contributor's Pending Revision. The review sheet compares the saved, proposed and current values; Acceptance skips fields changed since the proposed save. Accepting a creation makes the Park public.

Trusted Contributors and above can Reject a Revision and give a reason the author can see. Rejecting an Accepted edit restores the fields that have not changed since; rejecting an Accepted creation is limited to Moderators and Admins. That removes the Park and Rejects its Pending Revisions. A Removed Park's page explains its removal, and the public API returns `410 Gone`.

Admins can erase a Park's Revision payloads from the app container with `padb delete-park <id> --as <username> [--reason <reason>]`. The Park remains Removed, and the Rejected tab shows its creation as Deleted, with the reason but without the erased changes.

## Contributor profiles

Anyone can open a Contributor's profile from a Park's Revision history. The profile shows when they joined, their role if it is above Contributor, and their Revisions, newest first, with links to the Parks they saved. Signed-in Contributors can also open their own profile from **Your profile** in the account menu. The public API serves the same profile fields and paginated Revisions at `/api/v1/contributors/{username}` and `/api/v1/contributors/{username}/revisions`.

## Repository layout

```
src/            The app: routes, handlers, models, console commands
database/       Migrations and seeders
resources/      Pages, components, styles and views
tests/          Rust HTTP and unit tests
e2e/            Playwright and axe tests
docs/           Project and agent docs
```

`main` deploys [staging](https://staging.thepadb.org); a `v*` tag releases that build to [production](https://thepadb.org) after approval. See [deployment setup](AGENTS.md#deploys).

## Running locally

Install Docker with Compose, [Rust via rustup](https://rustup.rs/), Node.js (the version in `.node-version`), [Corepack](https://github.com/nodejs/corepack), [just](https://just.systems/) and the [Laravel CLI](https://laravel.com/rust/docs/installation#installing-the-laravel-cli), which runs the app's console commands (`laravel --version` should start with `Laravel CLI`). If your Node.js installation does not include Corepack, install it with `npm install --global corepack`. Corepack uses the pnpm version pinned in `package.json`.

From the repository root:

```sh
corepack enable
just install
cp .env.example .env
laravel key:generate
just dev
```

Copy `.env.example` and generate the app key only on first setup. Keep the key private. `just install` installs the JavaScript dependencies and Chromium. `just dev` starts Postgres and Mailpit, applies migrations, then runs the app, queue worker and Vite. Run `laravel db:seed` to load demo Parks, `laravel db:seed official_parks` to add UK Parks with their Attractions, and `laravel list` for every other console command. Open [PADB](http://localhost:8000), the [API docs](http://localhost:8000/docs/api), [Mailpit](http://localhost:8025) or the [component playground](http://localhost:8000/dev/components).

Keep both database URLs in `.env`: the app uses `DATABASE_URL`, while the public API uses the separate `DB_READ_ONLY_URL`. If you change the Postgres port, set `DB_PORT` and update both URLs.

Sign-ups are closed by default. Set `SIGNUPS_OPEN=true` in a development environment to try account creation and email verification. Sign up with just an email address, open the verification link in Mailpit, then set a username and password and accept the terms on the Welcome page. Password sign-in is available once Onboarding is complete. If already signed in to another account, verification and sign-in links ask before switching. The app sends verification, sign-in and password reset links through the SMTP mailer without a queue worker. For a real SMTP server, set `MAIL_MAILER=smtp`, `MAIL_HOST`, `MAIL_PORT`, `MAIL_ENCRYPTION` (`tls` or `starttls`) and, when required, `MAIL_USERNAME` and `MAIL_PASSWORD`.

```sh
just lint   # Rust and frontend checks, including generated TypeScript
just test   # Rust tests and Vitest; start Postgres with just up first
just e2e    # Playwright and axe against the built app and SSR service
```

Stop the development processes with Ctrl+C, then run `just down` to stop Postgres and Mailpit without deleting their data. See [AGENTS.md](AGENTS.md#commands) for build and deployment commands.

## Licensing

* **Code:** [AGPL-3.0](LICENSE). If you run a modified version as a service, you must publish your source.
* **Data:** [ODbL 1.0](DATA_LICENSE). If you use the data, you must credit PADB and share any improved database under the same licence.

## Contributing

See [CONTRIBUTING](https://github.com/thepadb/.github/blob/main/CONTRIBUTING.md).
