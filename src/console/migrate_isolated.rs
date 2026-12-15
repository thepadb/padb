use laravel::console::{Console, command};
use laravel::db;

/// Run migrations with a lock so only one instance migrates at a time.
#[command("migrate:isolated")]
async fn migrate_isolated(console: &mut Console) -> laravel::Result<()> {
    // Stand-in for Laravel PHP's migrate --isolated. See ADR 0017 and ADR 0022.
    db::transaction(async |_| {
        console.line("Waiting for the migration lock...");
        // See ADR 0024.
        db::query!("SELECT pg_advisory_xact_lock(hashtext('padb:migrate'))")
            .statement()
            .await?;
        console.line("Got the lock; migrating.");
        let exe =
            std::env::current_exe().map_err(|error| laravel::Error::msg(error.to_string()))?;
        let status = tokio::process::Command::new(exe)
            .args(["migrate", "--force"])
            .status()
            .await
            .map_err(|error| laravel::Error::msg(error.to_string()))?;
        if !status.success() {
            return Err(laravel::Error::msg("migrate --force failed"));
        }
        Ok(())
    })
    .await
}
