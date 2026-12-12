mod parks;

use laravel::db::seeder;

pub use parks::parks;

/// Seed the application's database with demo Parks.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    parks().await?;
    Ok(())
}
