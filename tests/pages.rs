use app::models::{Category, Park, Ride};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn home_is_an_inertia_page(app: Application) {
    let response = app.get("/").await;
    response
        .assert_ok()
        .assert_inertia()
        .component("Home")
        .equals("name", "Parks & Attractions Database");
    response.assert_head().title("Parks & Attractions Database");
}

#[laravel::test]
async fn browse_shares_country_codes_and_can_be_omitted_on_partial_reload(
    app: Application,
) -> laravel::Result<()> {
    create!(Park {
        name: "Browse Park",
        country: "GB-ENG"
    })
    .await?;
    let response = app.get("/").await;
    let page = response.assert_ok().assert_inertia();
    page.has_count("tree", 1).equals("tree.0", "GB-ENG");
    page.reload_only(&["viewer"])
        .await
        .has("viewer")
        .missing("tree");
    Ok(())
}

#[laravel::test]
async fn browse_endpoints_scope_ride_pages_to_their_park(app: Application) -> laravel::Result<()> {
    let first = create!(Park {
        name: "First Park",
        country: "GB-ENG"
    })
    .await?;
    let second = create!(Park {
        name: "Second Park",
        country: "GB-ENG"
    })
    .await?;
    let ride = create!(Ride {
        park_id: second.id,
        name: "Carousel",
        category: Category::Flat,
    })
    .await?;
    create!(Park {
        name: "Irish Park",
        country: "IE"
    })
    .await?;
    app.get(format!("/browse/destinations?country=GB-ENG&after={}", first.id))
        .await
        .assert_ok()
        .assert_json_count_at("destinations", 1)
        .assert_json_path(
            "destinations.0",
            serde_json::json!({ "type": "park", "id": second.id, "name": "Second Park", "country": "GB-ENG", "has_rides": true, "has_shows": false, "has_meet_and_greets": false, "has_walk_throughs": false, "has_restaurants": false, "has_shops": false, "has_events": false }),
        );
    app.get("/browse/destinations?country=AQ")
        .await
        .assert_ok()
        .assert_exact_json(serde_json::json!({ "destinations": [], "next": null }));
    app.get("/browse/destinations?country=XX")
        .await
        .assert_bad_request();
    app.get(format!("/browse/parks/{}/rides", first.id))
        .await
        .assert_ok()
        .assert_json_count_at("rides", 0);
    app.get(format!("/browse/parks/{}/rides", second.id))
        .await
        .assert_ok()
        .assert_json_count_at("rides", 1)
        .assert_json_path(
            "rides.0",
            serde_json::json!({ "id": ride.id, "name": "Carousel" }),
        );
    app.get(format!(
        "/browse/parks/{}/rides?after={}",
        second.id, ride.id
    ))
    .await
    .assert_ok()
    .assert_json_count_at("rides", 0);
    app.get("/browse/destinations?after=invalid")
        .await
        .assert_bad_request();
    Ok(())
}

#[laravel::test]
async fn ride_models_index_renders_for_readers(app: Application) {
    let page = app.get("/ride-models").await.assert_ok().assert_inertia();
    assert_eq!(page.page().component, "RideModels/Index");
    page.equals("ride_models", serde_json::json!([]));
    app.get("/ride-models/new").await.assert_status(302);
}

#[laravel::test]
async fn unknown_web_routes_render_the_not_found_page(app: Application) {
    let response = app.get("/nope").await;
    response
        .assert_not_found()
        .assert_inertia()
        .component("NotFound")
        .equals("status", 404);
    response
        .assert_head()
        .title("Not found · Parks & Attractions Database");
}

#[laravel::test]
async fn components_are_available_outside_production(app: Application) {
    app.get("/dev/components")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dev/Components");
}

#[tokio::test]
async fn components_are_not_registered_in_production() {
    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("INERTIA_SSR", "false"),
            ("DB_READ_ONLY_URL", "postgres://padb_read@localhost/padb"),
        ])
        .create();
    assert!(
        !app.routes()
            .iter()
            .any(|route| route.uri == "/dev/components")
    );
    app.get("/dev/components")
        .await
        .assert_not_found()
        .assert_inertia()
        .component("NotFound");
}

#[tokio::test]
async fn public_api_docs_are_available_to_guests_in_production() {
    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("DB_READ_ONLY_URL", "postgres://padb_read@localhost/padb"),
        ])
        .create();
    laravel_openapi::remember_routes(&app);

    let page = app.get("/docs/api").await;
    page.assert_ok();
    assert!(page.text().contains("<elements-api"));

    let document = app.get("/docs/api.json").await;
    document.assert_ok();
    assert!(document.text().contains("\"/health\""));
}
