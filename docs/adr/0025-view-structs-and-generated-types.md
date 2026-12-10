# Pages and the API send view structs, never models; their types are generated

Every Inertia page's props and every `/api/v1` response is a struct of its own, shaped for its reader and built from models in the handler (Laravel's API Resource pattern), never a model serialised as it is. A new column, private or not, then reaches a page or the API only when someone adds it to a view struct (ADR 0011), and the published API's shapes change only on purpose.

The TypeScript and the API's description are generated from those structs, never written by hand:

* **Page props:** `laravel-rust-typegen` reads structs deriving `Serialize`, `JsonSchema` and `typegen::Page` (`#[page("Parks/Show")]`) and writes `resources/js/generated/`: types, pages, enums and route helpers (`parks.show.url({ park })`). The generated files are committed. `pnpm run typecheck` checks that the generated files are current before running TypeScript. A Rust prop rename fails that first check until you regenerate, then fails TypeScript wherever a page still uses the old name.
* **The public API:** `laravel-openapi`, a port of Laravel PHP's Scramble, builds an OpenAPI 3.1 document from the `/api/v1` routes and the Resource structs they return, taking descriptions from doc comments. API handlers are named functions, since closures are listed without detail. The docs are public, in production too, at `/docs/api`.

Both read `schemars` derives, so both use one exactly pinned version of `schemars`, and a view struct holds IDs as strings, since Laravel Rust's `Uuid` has no `JsonSchema`. Enums in props or responses derive `JsonSchema` too.

We chose generated types over hand-written ones, which drift silently from what the server sends. If either generator stops fitting, the fallbacks are hand-written OpenAPI annotations (utoipa) for the API, and hand-written TypeScript types for the pages.
