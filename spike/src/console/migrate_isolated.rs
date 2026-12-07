// PROTOTYPE: Laravel PHP's `migrate --isolated`. Holds a Postgres advisory lock while a child runs `migrate --force`,
// so replicas starting together migrate one at a time. See ADR 0017.
use laravel::console::{Console, command};
use laravel::db;

/// Run migrations with a lock so only one instance migrates at a time.
#[command("migrate:isolated")]
async fn migrate_isolated(console: &mut Console) -> laravel::Result<()> {
    db::transaction(async |_| {
        console.line("Waiting for the migration lock...");
        db::query!("SELECT pg_advisory_xact_lock(hashtext('padb:migrate'))").statement().await?;
        console.line("Got the lock; migrating.");
        let exe = std::env::current_exe().map_err(|e| laravel::Error::msg(e.to_string()))?;
        let status = tokio::process::Command::new(exe)
            .args(["migrate", "--force"])
            .status()
            .await
            .map_err(|e| laravel::Error::msg(e.to_string()))?;
        if !status.success() {
            return Err(laravel::Error::msg("migrate --force failed"));
        }
        Ok(())
    })
    .await
}
