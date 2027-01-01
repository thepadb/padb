use app::models::{Revision, Role, User};
use laravel::hash::Password;
use laravel::model::create;
use laravel::str::uuid7;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn countries_are_empty_without_destinations(app: Application) {
    app.get("/api/v1/countries")
        .await
        .assert_ok()
        .assert_exact_json(json!({ "countries": [] }));
}

#[laravel::test]
async fn countries_count_live_parks_only(app: Application) -> laravel::Result<()> {
    let admin = create!(User {
        public_id: uuid7(),
        name: "",
        email: "admin@example.com",
        username: "Admin",
        password: Password::from("a long test password"),
        role: Role::Admin,
        review_passed_at: laravel::now(),
        email_verified_at: laravel::now(),
        terms_accepted_at: laravel::now(),
        terms_version: "2026-12-01",
    })
    .await?;
    let mut ids = Vec::new();
    for (name, country) in [
        ("Irish Park", "IE"),
        ("First Park", "GB-ENG"),
        ("Second Park", "GB-ENG"),
    ] {
        app.post("/parks")
            .acting_as(&admin)
            .form([("name", name), ("country", country)])
            .await
            .assert_redirect();
        let revision = Revision::query()
            .filter(Revision::contributor_id.eq(admin.id))
            .order_by(Revision::id.desc())
            .first()
            .await?
            .unwrap();
        ids.push(revision.record_id);
    }
    app.get("/api/v1/countries")
        .await
        .assert_ok()
        .assert_exact_json(json!({
            "countries": [{"code": "GB-ENG", "destinations": 2}, {"code": "IE", "destinations": 1}]
        }));

    for park in &ids[..2] {
        app.command(&format!("delete-park {park} --as Admin"))
            .await
            .assert_successful();
    }
    app.get("/api/v1/countries")
        .await
        .assert_ok()
        .assert_exact_json(json!({ "countries": [{"code": "GB-ENG", "destinations": 1}] }));
    Ok(())
}
