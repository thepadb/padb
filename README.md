# Parks & Attractions Database (PADB)

An open, community-edited database of parks, rides and attractions, with a public API.

> **Status:** early planning. Nothing is usable yet.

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

## Repository layout

```
src/            The app: routes, handlers, models, console commands
database/       Migrations
resources/      Pages, components, styles and views
tests/          Rust HTTP and unit tests
e2e/            Playwright and axe tests
docs/           Project and agent docs
```

`apps/` and `packages/` hold the previous app, which is being removed.

## Running locally

The Laravel Rust app is being built on the `laravel-rust` branch. Its commands are in [AGENTS.md](AGENTS.md#commands), and this section gains the full setup with the app itself (#163). To run the previous app for comparison, see [docs/port/old-app.md](docs/port/old-app.md).

## Licensing

* **Code:** [AGPL-3.0](LICENSE). If you run a modified version as a service, you must publish your source.
* **Data:** [ODbL 1.0](DATA_LICENSE). If you use the data, you must credit PADB and share any improved database under the same licence.

## Contributing

See [CONTRIBUTING](https://github.com/thepadb/.github/blob/main/CONTRIBUTING.md).
