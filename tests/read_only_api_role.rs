//! Verifies the `padb_read` database role can read published tables and refuses API writes. See ADR 0020.

use laravel::db;
use laravel::http::StatusCode;
use laravel::str::Uuid;
use laravel::testing::prelude::*;

async fn attempt_write() -> (StatusCode, String) {
    let id = Uuid::new_v4();
    match db::query!(
        "INSERT INTO parks (id, name, country, created_at, updated_at) \
         VALUES ({id}, 'Sneaky Park', 'GB', now(), now())"
    )
    .statement()
    .await
    {
        Ok(_) => (StatusCode::CREATED, "unexpectedly succeeded".to_owned()),
        Err(error) => (StatusCode::FORBIDDEN, error.to_string()),
    }
}

#[tokio::test]
async fn api_request_that_tries_to_write_is_refused_by_the_database_role() -> laravel::Result<()> {
    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_ENV", "production"), ("INERTIA_SSR", "false")])
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.post("/v1/_test-write", attempt_write);
            });
        })
        .create();

    app.command("migrate --force").await.assert_successful();

    // Real API GET runs on `read_only` (`padb_read`) and succeeds.
    app.get("/api/v1/parks").await.assert_ok();
    app.get("/api/v1/manufacturers").await.assert_ok();
    app.get("/api/v1/operators").await.assert_ok();
    app.get("/api/v1/rides").await.assert_ok();
    app.get("/api/v1/ride-models").await.assert_ok();
    app.get("/api/v1/shows").await.assert_ok();
    app.get("/api/v1/meet-and-greets").await.assert_ok();
    app.get("/api/v1/walk-throughs").await.assert_ok();
    app.get("/api/v1/contributors/system").await.assert_ok();
    app.get("/api/v1/contributors/system/revisions")
        .await
        .assert_ok();

    // Real API request attempting a write through the API middleware is refused by Postgres.
    let write_response = app.post("/api/v1/_test-write").await;
    write_response.assert_status(403);
    let body = write_response.text().to_lowercase();
    assert!(
        body.contains("permission denied"),
        "expected PostgreSQL permission denied, got: {body}"
    );

    // `padb_read` can SELECT published tables and cannot SELECT private tables.
    app.scope(async || {
        db::using_connection("read_only", async {
            db::query!("SELECT count(*) AS count FROM parks")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM areas")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM park_status_histories")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM park_name_histories")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM manufacturers")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM manufacturer_name_histories")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM operators")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM operator_name_histories")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM park_operator_histories")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM rides")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM ride_name_histories")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM ride_status_histories")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM ride_models")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM ride_model_name_histories")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM ride_coasters")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM ride_model_coasters")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM shows")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM show_name_histories")
                .statement()
                .await?;
            db::query!("SELECT count(*) AS count FROM show_status_histories")
                .statement()
                .await?;
            for table in [
                "meet_and_greets",
                "meet_and_greet_name_histories",
                "meet_and_greet_status_histories",
                "walk_throughs",
                "walk_through_name_histories",
                "walk_through_status_histories",
            ] {
                db::table(table).exists().await?;
            }

            let private_err = db::query!("SELECT count(*) FROM sessions")
                .statement()
                .await
                .expect_err("padb_read must not be able to read sessions");
            let private_message = private_err.to_string().to_lowercase();
            assert!(
                private_message.contains("permission denied"),
                "expected permission denied on sessions, got: {private_err}"
            );
            for sql in [
                "SELECT email FROM users",
                "SELECT id FROM users",
                "SELECT changes FROM revisions",
            ] {
                let error = db::default_connection()?
                    .query(sql)
                    .select()
                    .await
                    .expect_err("padb_read must only read public columns and views");
                assert!(error.to_string().contains("permission denied"), "{error}");
            }

            Ok::<(), laravel::Error>(())
        })
        .await
    })
    .await
}
