use laravel::testing::prelude::*;

#[laravel::test]
async fn public_api_answers_health_check(app: Application) {
    let response = app.get("/api/v1/health").await;
    response.assert_ok();
    assert_eq!(response.text(), "ok");
}

#[laravel::test]
async fn the_application_answers_health_check(app: Application) {
    let response = app.get("/health").await;
    response.assert_ok();
    assert_eq!(response.text(), "ok");
}

#[laravel::test]
async fn unknown_api_routes_are_not_found(app: Application) {
    app.get("/api/v1/nope")
        .header("Accept", "application/json")
        .await
        .assert_not_found();
}

async fn connection_name() -> String {
    laravel::db::manager().default_connection_name()
}

#[tokio::test]
async fn api_uses_the_default_connection_with_refresh_database() {
    let app = app::testing::configure()
        .with_env("DB_READ_ONLY_URL", "")
        .with_routing(|routes, _| {
            routes.api(|route| {
                route.get("/connection", connection_name);
            });
        })
        .create();

    let response = app.get("/api/connection").await;
    response.assert_ok();
    assert_eq!(
        response.text(),
        app.config()
            .section::<laravel::config::database::Database>()
            .default
    );
}

#[tokio::test]
async fn api_uses_the_read_only_connection_in_production() {
    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("DB_READ_ONLY_URL", "postgres://padb_read@localhost/padb"),
        ])
        .with_routing(|routes, _| {
            routes.api(|route| {
                route.get("/connection", connection_name);
            });
        })
        .create();

    let response = app.get("/api/connection").await;
    response.assert_ok();
    assert_eq!(response.text(), "read_only");
}

#[test]
#[should_panic(expected = "DB_READ_ONLY_URL must point to the read-only database role")]
fn production_rejects_a_blank_read_only_url() {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_ENV", "production"), ("DB_READ_ONLY_URL", " ")])
        .create();
}
