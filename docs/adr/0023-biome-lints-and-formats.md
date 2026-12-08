# Biome lints and formats the frontend, a deliberate exception

PADB is built as if it had always been a Laravel Rust app, following the Laravel Rust scaffold wherever it has an answer. Linting and formatting the frontend is the one deliberate exception: Biome (`biome.json`, pinned exactly in `package.json`) lints and formats TypeScript, JavaScript, JSON and CSS, in place of the scaffold's `vp check`. Vite Plus stays for everything else it does: the dev server (`vp dev`), building (`vp build`, `vp build --ssr`) and Vitest (`vp test`). Rust is formatted with `cargo fmt` and linted with `cargo clippy`, as the scaffold does.

So `vp check` is never run, and `vite.config.ts` has no `lint` or `fmt` settings; `biome.json` is the only place lint and format rules live. Files that are generated (`resources/js/generated/`) or built (`public/build/`, `bootstrap/ssr/`) are not checked.

We chose Biome because its configuration already holds the project's rules, and the components carried across were written to them: keeping it means they move without being reformatted or relinted under rules nobody chose. The cost is one tool the scaffold doesn't ship, which a future reader may wonder about; hence this record.
