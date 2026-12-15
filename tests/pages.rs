use app::models::Park;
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
async fn browse_shares_only_park_names_and_ids_and_can_be_omitted_on_partial_reload(
    app: Application,
) -> laravel::Result<()> {
    let park = create!(Park {
        name: "Browse Park",
        country: "GB"
    })
    .await?;
    let response = app.get("/").await;
    let page = response.assert_ok().assert_inertia();
    page.has_count("tree.parks", 1).equals(
        "tree.parks.0",
        serde_json::json!({ "id": park.id, "name": "Browse Park" }),
    );
    page.reload_only(&["viewer"])
        .await
        .has("viewer")
        .missing("tree");
    Ok(())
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
