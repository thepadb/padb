# The app applies its migrations when it starts

The app's binary embeds the migrations it was built with and applies any that are missing before it serves. Its container starts with `migrate:isolated`, then serves: it takes a Postgres advisory lock (`pg_advisory_xact_lock`) and runs `migrate --force` while holding it, so several instances starting at once apply each migration only once, the rest waiting and then finding nothing to do. A deploy is then just "start the new image": no separate migration job, and the schema can never be older than the code running against it. Laravel Rust's own `migrate` takes no lock; `migrate:isolated` is the app's console command standing in for Laravel PHP's `migrate --isolated` until Laravel Rust has it, then deleted (ADR 0022).

The cost is that migrations must stay backwards compatible with the previous release. While a deploy rolls over, the old instance runs against the new schema, and rolling back an image does not roll back its migrations. So a migration only adds; dropping or renaming a column waits for a later release once no running code reads it.

We chose this over Laravel's usual separate `migrate --force` step in the deploy pipeline because Dokploy has no simple hook for one-off jobs, and a forgotten migration would break staging silently.
