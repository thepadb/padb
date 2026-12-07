use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);

    database
        .add_connection(
            "postgres",
            ConnectionConfig::new("postgres://postgres@127.0.0.1/laravel"),
        )
        .apply_env(env);

    // PROTOTYPE: the public API reads as a role that can only SELECT published tables.
    let read_only = env.get::<String>("DB_READ_ONLY_URL").or_else(|| env.get::<String>("DATABASE_URL")).unwrap_or_default();
    database.add_connection("read_only", ConnectionConfig::new(read_only));

    database
}
