use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);

    // See ADR 0020.
    if env.get::<String>("APP_ENV").as_deref() == Some("testing") {
        return database;
    }

    let url = env
        .get::<String>("DB_READ_ONLY_URL")
        .filter(|url| !url.trim().is_empty())
        .expect("DB_READ_ONLY_URL must point to the read-only database role");
    database.add_connection("read_only", ConnectionConfig::new(url));

    database
}
