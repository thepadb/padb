//! The API's role is refused the website's `auth` schema, where Better Auth keeps private login details. See ADR 0020

use sqlx::{Connection, PgConnection, PgPool};

/// A superuser on the same server, to set up what only the website's role may own; defaults to the local database's.
fn admin_url(database: &str) -> String {
    let base = std::env::var("ADMIN_DATABASE_URL").unwrap_or_else(|_| {
        let port = std::env::var("DB_PORT").unwrap_or_else(|_| "55432".to_owned());
        format!("postgres://padb:padb@localhost:{port}/padb")
    });
    let (server, _) = base.rsplit_once('/').expect("a database URL");
    format!("{server}/{database}")
}

#[sqlx::test]
async fn the_api_role_cannot_read_the_auth_schema(db: PgPool) {
    let database: String = sqlx::query_scalar("SELECT current_database()")
        .fetch_one(&db)
        .await
        .unwrap();
    // As `db/roles.sql` sets up every database
    let mut admin = PgConnection::connect(&admin_url(&database)).await.unwrap();
    sqlx::raw_sql(include_str!("../../../db/roles.sql"))
        .execute(&mut admin)
        .await
        .unwrap();
    sqlx::raw_sql(
        "CREATE TABLE auth.user (email text); INSERT INTO auth.user VALUES ('someone@example.com')",
    )
    .execute(&mut admin)
    .await
    .unwrap();

    let refused = sqlx::query("SELECT email FROM auth.user")
        .fetch_all(&db)
        .await;
    assert!(
        matches!(&refused, Err(sqlx::Error::Database(error)) if error.code().as_deref() == Some("42501")),
        "the API's role read the auth schema: {refused:?}"
    );
    let is_superuser: bool =
        sqlx::query_scalar("SELECT rolsuper FROM pg_roles WHERE rolname = current_user")
            .fetch_one(&db)
            .await
            .unwrap();
    assert!(
        !is_superuser,
        "the API connects as a superuser, which no schema can refuse"
    );
}
