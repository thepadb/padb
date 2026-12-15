use laravel::Application;
use laravel::config::database::Source;
use laravel::db;
use laravel::foundation::ApplicationBuilder;
use laravel::testing::MakesConsoleRequests;

pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    test_application().refresh_database()
}

fn test_application() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_ENV", "testing"), ("INERTIA_SSR", "false")])
}

// Stand-in for Laravel PHP's DatabaseTruncation. See ADR 0022.
pub async fn with_truncated_database<T>(
    test: impl AsyncFnOnce(&Application) -> laravel::Result<T>,
) -> laravel::Result<T> {
    let admin = test_application().create();
    let config = &admin.config().database;
    let Some(Source::Url(source)) = config
        .connections
        .get(&config.default)
        .map(|config| &config.source)
    else {
        return Err(laravel::Error::msg(
            "Truncation tests need a PostgreSQL DATABASE_URL",
        ));
    };
    let mut url = reqwest::Url::parse(source)
        .map_err(|_| laravel::Error::msg("Truncation tests need a valid DATABASE_URL"))?;
    if !matches!(url.scheme(), "postgres" | "postgresql") {
        return Err(laravel::Error::msg("Truncation tests need PostgreSQL"));
    }
    let name = format!(
        "padb_truncation_{:x}",
        url.path().as_bytes().iter().fold(0u64, |hash, byte| {
            hash.wrapping_mul(31).wrapping_add(u64::from(*byte))
        })
    );
    url.set_path(&name);
    let application = test_application()
        .with_env("DATABASE_URL", url.as_str())
        .create();

    admin.scope(async || {
        db::transaction(async |lock| {
            // See ADR 0024.
            lock.query("SELECT pg_advisory_xact_lock(hashtext($1))").bind(name).statement().await?;
            application.command("migrate --force").await.assert_successful();
            application.scope(async || {
                let connection = db::default_connection()?.outside_transaction();
                // See ADR 0024.
                connection.query(
                    "DO $$ DECLARE tables text;
                     BEGIN
                         SELECT string_agg(format('%I.%I', schemaname, tablename), ', ') INTO tables
                         FROM pg_tables WHERE schemaname = current_schema() AND tablename <> 'migrations';
                         IF tables IS NOT NULL THEN
                             EXECUTE 'TRUNCATE ' || tables || ' RESTART IDENTITY CASCADE';
                         END IF;
                     END $$",
                ).statement().await
            }).await?;
            test(&application).await
        }).await
    }).await
}
