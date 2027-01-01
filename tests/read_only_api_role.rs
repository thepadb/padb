//! Verifies the `padb_read` database role can read published tables and refuses API writes. See ADR 0020.

use std::net::Ipv6Addr;

use app::models::{ApiKey, User};
use laravel::config::database::Source;
use laravel::db::sqlx::AssertSqlSafe;
use laravel::db::{self, Values};
use laravel::http::StatusCode;
use laravel::model::create;
use laravel::str::{self, Uuid, uuid7};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use tokio::sync::OnceCell;

async fn migrate(app: &Application) {
    static MIGRATED: OnceCell<()> = OnceCell::const_new();
    MIGRATED
        .get_or_init(|| async {
            app.command("migrate --force").await.assert_successful();
        })
        .await;
}

async fn attempt_write() -> (StatusCode, String) {
    let id = Uuid::new_v4();
    match db::query!(
        "INSERT INTO parks (id, name, country, created_at, updated_at) \
         VALUES ({id}, 'Sneaky Park', 'GB-ENG', now(), now())"
    )
    .statement()
    .await
    {
        Ok(_) => (StatusCode::CREATED, "unexpectedly succeeded".to_owned()),
        Err(error) => (StatusCode::FORBIDDEN, error.to_string()),
    }
}

async fn database_role() -> laravel::Result<String> {
    db::query!("SELECT current_user::text")
        .scalar::<String>()
        .await?
        .ok_or_else(|| laravel::Error::msg("No database role"))
}

#[tokio::test]
async fn public_api_throttles_with_the_database_cache_before_switching_roles() {
    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("INERTIA_SSR", "false"),
            ("CACHE_STORE", "database"),
            ("API_REQUESTS_PER_MINUTE", "1"),
        ])
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.get("/v1/_test-role", database_role);
            });
        })
        .create();

    migrate(&app).await;
    let client = Ipv6Addr::from(Uuid::new_v4().as_u128());
    let allowed = app.get("/api/v1/_test-role").with_ip(client).await;
    allowed
        .assert_ok()
        .assert_header("X-RateLimit-Limit", "1")
        .assert_header("X-RateLimit-Remaining", "0");
    assert_eq!(allowed.text(), "padb_read");

    app.get("/api/v1/_test-role")
        .with_ip(client)
        .await
        .assert_status(429)
        .assert_header_present("Retry-After");
}

#[tokio::test]
async fn an_api_key_is_checked_and_marked_used_before_switching_roles() -> laravel::Result<()> {
    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("INERTIA_SSR", "false"),
            ("CACHE_STORE", "database"),
            ("API_KEY_REQUESTS_PER_MINUTE", "2"),
        ])
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.get("/v1/_test-role", database_role);
            });
        })
        .create();

    migrate(&app).await;
    let (user_id, key) = app
        .scope(async || {
            let name = Uuid::new_v4().simple().to_string();
            let user = create!(User {
                public_id: str::uuid7(),
                name: "",
                email: format!("{name}@example.com"),
                username: &name[..20],
            })
            .await?;
            let key = ApiKey::issue(user.id, "Role check").await?;
            Ok::<_, laravel::Error>((user.id, key.expect("under the cap")))
        })
        .await?;

    let allowed = app
        .get("/api/v1/_test-role")
        .header("Authorization", format!("Bearer {key}"))
        .await;
    allowed.assert_ok().assert_header("X-RateLimit-Limit", "2");
    assert_eq!(allowed.text(), "padb_read");

    app.scope(async || {
        let used = ApiKey::query()
            .filter(ApiKey::user_id.eq(user_id))
            .first()
            .await?;
        assert!(used.is_some_and(|key| key.last_used_at.is_some()));
        // These tests commit to the shared database.
        User::query().filter(User::id.eq(user_id)).delete().await?;
        Ok::<(), laravel::Error>(())
    })
    .await
}

#[tokio::test]
async fn api_request_that_tries_to_write_is_refused_by_the_database_role() -> laravel::Result<()> {
    let configure = || {
        app::configure()
            .for_testing(env!("CARGO_MANIFEST_DIR"))
            .with_envs([("APP_ENV", "production"), ("INERTIA_SSR", "false")])
    };
    let admin = configure().create();
    let database = &admin.config().database;
    let database_url = |name: &str| -> laravel::Result<reqwest::Url> {
        let Some(Source::Url(url)) = database.connections.get(name).map(|config| &config.source)
        else {
            return Err(laravel::Error::msg(
                "Read-only role tests require PostgreSQL URLs",
            ));
        };
        reqwest::Url::parse(url).map_err(|_| laravel::Error::msg("Invalid PostgreSQL URL"))
    };
    let mut app_url = database_url(&database.default)?;
    let mut read_url = database_url("read_only")?;
    let name = format!("padb_read_role_{}", uuid7().simple());
    app_url.set_path(&name);
    read_url.set_path(&name);

    admin
        .scope(async || {
            db::default_connection()?
                .query(AssertSqlSafe(format!("CREATE DATABASE {name}")))
                .statement()
                .await
        })
        .await?;

    let app = configure()
        .with_envs([
            ("DATABASE_URL", app_url.as_str()),
            ("DB_READ_ONLY_URL", read_url.as_str()),
        ])
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.post("/v1/_test-write", attempt_write);
            });
        })
        .create();
    let result = tokio::spawn(check_role(app.clone())).await;
    app.scope(async || -> laravel::Result<()> {
        db::connection("read_only")?.close().await;
        db::default_connection()?.close().await;
        Ok(())
    })
    .await?;
    admin
        .scope(async || {
            db::default_connection()?
                .query(AssertSqlSafe(format!("DROP DATABASE {name}")))
                .statement()
                .await
        })
        .await?;
    match result {
        Ok(result) => result,
        Err(error) if error.is_panic() => std::panic::resume_unwind(error.into_panic()),
        Err(error) => Err(laravel::Error::msg(error.to_string())),
    }
}

async fn read_record(app: &Application, path: &str, key: &str, park: Uuid, id: Uuid) -> Value {
    let list = app.get(format!("/api/v1/{path}?park={park}")).await;
    list.assert_ok()
        .assert_json_path(&format!("{key}.0.id"), id);
    let detail = app.get(format!("/api/v1/{path}/{id}")).await;
    detail.assert_ok().assert_json_path("id", id);
    let detail = detail.json();
    assert_eq!(list.json()[key][0], detail, "{path} list and detail");
    detail
}

async fn check_role(app: Application) -> laravel::Result<()> {
    app.command("migrate --force").await.assert_successful();
    let park = uuid7();
    let restaurant = uuid7();
    let shop = uuid7();
    let event = uuid7();
    let occurrence = uuid7();
    let members = [
        ("rides", "rides", "ride", uuid7(), "Park Ride"),
        ("shows", "shows", "show", uuid7(), "Park Show"),
        (
            "meet-and-greets",
            "meet_and_greets",
            "meet_and_greet",
            uuid7(),
            "Park Meet & Greet",
        ),
        (
            "walk-throughs",
            "walk_throughs",
            "walk_through",
            uuid7(),
            "Park Walk-through",
        ),
        (
            "restaurants",
            "restaurants",
            "restaurant",
            restaurant,
            "Park Cafe",
        ),
        ("shops", "shops", "shop", shop, "Park Shop"),
    ];
    app.scope(async || -> laravel::Result<()> {
        db::query!(
            "INSERT INTO parks (id, name, country, created_at, updated_at)
             VALUES ({park}, 'Public Park', 'GB-ENG', now(), now())"
        )
        .statement()
        .await?;
        db::query!(
            "INSERT INTO events (id, park_id, name, season, created_at, updated_at)
             VALUES ({event}, {park}, 'Fright Nights', 'halloween', now(), now())"
        )
        .statement()
        .await?;
        db::query!(
            "INSERT INTO event_names (event_id, position, name)
             VALUES ({event}, 0, 'Fright Nights')"
        )
        .statement()
        .await?;
        db::query!(
            "INSERT INTO occurrences (id, event_id, position, start_date, start_precision)
             VALUES ({occurrence}, {event}, 0, DATE '2025-10-31', 'day')"
        )
        .statement()
        .await?;
        for (table, id, name, names, statuses, owner) in [
            (
                "restaurants",
                restaurant,
                "Park Cafe",
                "restaurant_names",
                "restaurant_statuses",
                "restaurant_id",
            ),
            (
                "shops",
                shop,
                "Park Shop",
                "shop_names",
                "shop_statuses",
                "shop_id",
            ),
        ] {
            db::table(table)
                .insert(
                    Values::new()
                        .set("id", id)
                        .set("park_id", park)
                        .set("name", name)
                        .set("created_at", laravel::now())
                        .set("updated_at", laravel::now()),
                )
                .await?;
            db::table(names)
                .insert(
                    Values::new()
                        .set(owner, id)
                        .set("position", 0)
                        .set("name", name),
                )
                .await?;
            db::table(statuses)
                .insert(
                    Values::new()
                        .set(owner, id)
                        .set("position", 0)
                        .set("status", "operating"),
                )
                .await?;
        }
        for (_, table, kind, id, name) in members {
            if id != restaurant && id != shop {
                let mut values = Values::new()
                    .set("id", id)
                    .set("park_id", park)
                    .set("name", name)
                    .set("created_at", laravel::now())
                    .set("updated_at", laravel::now());
                if kind == "ride" {
                    values = values.set("category", "flat");
                }
                db::table(table).insert(values).await?;
            }
            db::table("occurrence_members")
                .insert(
                    Values::new()
                        .set("occurrence_id", occurrence)
                        .set(format!("{kind}_id"), id),
                )
                .await?;
        }
        Ok(())
    })
    .await?;

    for (kind, id, name) in [
        ("restaurants", restaurant, "Park Cafe"),
        ("shops", shop, "Park Shop"),
    ] {
        let record = read_record(&app, kind, kind, park, id).await;
        assert_eq!(record["name_history"][0]["name"], name);
        assert_eq!(record["status_history"][0]["status"], "operating");
    }
    let record = read_record(&app, "events", "events", park, event).await;
    assert_eq!(record["season"], "halloween");
    assert_eq!(record["name_history"][0]["name"], "Fright Nights");
    assert_eq!(record["occurrences"][0]["id"], occurrence.to_string());
    assert_eq!(record["occurrences"][0]["start"], "2025-10-31");
    let listed = record["occurrences"][0]["members"]
        .as_array()
        .expect("members");
    assert_eq!(listed.len(), members.len());
    for (path, key, kind, id, name) in members {
        assert!(listed.contains(&json!({"id": id, "kind": kind, "name": name})));
        let member = read_record(&app, path, key, park, id).await;
        assert_eq!(member["seasonal"], true, "{path}");
        assert_eq!(
            member["occurrences"],
            json!([{
                "id": occurrence,
                "event": { "id": event, "name": "Fright Nights" },
                "start": "2025-10-31",
                "end": null
            }]),
            "{path}"
        );
    }

    // Real API GET runs on `read_only` (`padb_read`) and succeeds.
    app.get("/api/v1/changes").await.assert_ok();
    app.get("/api/v1/parks").await.assert_ok();
    app.get("/api/v1/resorts").await.assert_ok();
    app.get("/api/v1/hotels").await.assert_ok();
    app.get("/api/v1/districts").await.assert_ok();
    app.get("/api/v1/destinations").await.assert_ok();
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
                "resorts",
                "resort_name_histories",
                "resort_status_histories",
                "resort_operator_histories",
                "hotels",
                "hotel_name_histories",
                "hotel_status_histories",
                "districts",
                "district_name_histories",
                "district_status_histories",
                "meet_and_greets",
                "meet_and_greet_name_histories",
                "meet_and_greet_status_histories",
                "walk_throughs",
                "walk_through_name_histories",
                "walk_through_status_histories",
                "restaurants",
                "restaurant_names",
                "restaurant_statuses",
                "shops",
                "shop_names",
                "shop_statuses",
                "events",
                "event_names",
                "occurrences",
                "occurrence_members",
                "dumps",
            ] {
                db::table(table).exists().await?;
            }

            let keys_err = db::query!("SELECT count(*) FROM api_keys")
                .statement()
                .await
                .expect_err("padb_read must not be able to read API keys");
            assert!(
                keys_err.to_string().contains("permission denied"),
                "{keys_err}"
            );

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
