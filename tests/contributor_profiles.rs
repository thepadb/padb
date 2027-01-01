use app::models::{Role, User};
use laravel::hash::Password;
use laravel::model::create;
use laravel::str;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn contributor(username: &str, role: Role) -> laravel::Result<User> {
    create!(User {
        public_id: str::uuid7(),
        name: "",
        email: format!("{username}@example.test"),
        email_verified_at: laravel::now(),
        password: Password::from("a long test password"),
        username: username,
        role: role,
        terms_accepted_at: laravel::now(),
        review_passed_at: laravel::now(),
        terms_version: "2026-12-01",
        joined_at: "2026-12-03T10:15:00Z"
            .parse::<laravel::time::Timestamp>()
            .unwrap(),
    })
    .await
}

async fn create_park(app: &Application, author: &User, name: &str) -> String {
    let response = app
        .post("/parks")
        .acting_as(author)
        .form([("name", name), ("country", "GB-ENG")])
        .await;
    response.assert_status(302);
    response.header("location").unwrap()[7..43].to_owned()
}

#[laravel::test]
async fn a_profile_gives_only_public_fields_and_matches_the_username_in_any_case(
    app: Application,
) -> laravel::Result<()> {
    let mut user = contributor("ParkReader", Role::Moderator).await?;
    laravel::model::update!(user {
        terms_version: "2000-01-01"
    })
    .await?;
    let expected = json!({"username": "ParkReader", "created_at": "2026-12-03T10:15:00Z", "role": "moderator"});
    app.get("/api/v1/contributors/parkREADER")
        .await
        .assert_ok()
        .assert_exact_json(expected.clone());
    app.post("/accept-terms")
        .acting_as(&user)
        .form([("terms", "on"), ("terms_version", "2026-12-01")])
        .await
        .assert_status(302);
    app.get("/contributors/parkreader")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Contributors/Show")
        .equals("contributor", expected)
        .equals("revisions", json!({"revisions": [], "next": null}));
    Ok(())
}

#[laravel::test]
async fn the_system_contributor_and_empty_history_answer_like_any_other(app: Application) {
    app.get("/api/v1/contributors/SYSTEM")
        .await
        .assert_ok()
        .assert_json_path("username", "system")
        .assert_json_path("role", "contributor");
    app.get("/api/v1/contributors/system/revisions")
        .await
        .assert_ok()
        .assert_exact_json(json!({"revisions": [], "next": null}));
}

#[laravel::test]
async fn an_unknown_username_is_not_found_and_invalid_paging_is_json(app: Application) {
    for path in [
        "/api/v1/contributors/unknown",
        "/api/v1/contributors/unknown/revisions",
    ] {
        app.get(path)
            .await
            .assert_not_found()
            .assert_json_path("error", "Contributor not found");
    }
    for query in [
        "limit=0",
        "limit=101",
        "limit=ten",
        "after=nope",
        "limit=1&limit=2",
    ] {
        app.get(format!("/api/v1/contributors/system/revisions?{query}"))
            .await
            .assert_status(400)
            .assert_json_structure(json!(["error"]));
    }
    app.get("/contributors/unknown")
        .await
        .assert_not_found()
        .assert_inertia()
        .component("NotFound");
}

#[laravel::test]
async fn revisions_match_park_history_and_page_across_records_while_revisions_land(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Author", Role::Contributor).await?;
    let other = contributor("Other", Role::Contributor).await?;
    let older = create_park(&app, &author, "First Park").await;
    let newer = create_park(&app, &author, "Second Park").await;
    create_park(&app, &other, "Another Contributor's Park").await;
    let path = "/api/v1/contributors/AUTHOR/revisions";
    let first = app.get(format!("{path}?limit=1")).await;
    first.assert_ok().assert_json_count_at("revisions", 1);
    let first: Value = serde_json::from_str(&first.text()).unwrap();
    assert_eq!(first["revisions"][0]["record"]["id"], newer);
    let park_history = app.get(format!("/api/v1/parks/{newer}/revisions")).await;
    park_history.assert_ok();
    let park_history: Value = serde_json::from_str(&park_history.text()).unwrap();
    assert_eq!(first["revisions"], park_history["revisions"]);

    create_park(&app, &author, "Third Park").await;
    let cursor = first["next"].as_str().unwrap();
    app.get(format!("{path}?limit=1&after={cursor}"))
        .await
        .assert_ok()
        .assert_json_count_at("revisions", 1)
        .assert_json_path("revisions.0.record.id", older)
        .assert_json_path("next", Value::Null);
    Ok(())
}

#[laravel::test]
async fn renaming_and_deleting_keep_revisions_under_the_current_username(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Original", Role::Contributor).await?;
    let park = create_park(&app, &author, "First Park").await;
    app.post("/settings/username")
        .acting_as(&author)
        .form([("username", "Renamed")])
        .await
        .assert_redirect_to("/settings");
    app.get("/api/v1/contributors/Original")
        .await
        .assert_not_found();
    app.get("/api/v1/contributors/Renamed/revisions")
        .await
        .assert_ok()
        .assert_json_path("revisions.0.author", "Renamed");
    let rename = User::find(author.id).await?.unwrap();
    app.post("/account/delete")
        .acting_as(&rename)
        .with_session(json!({"signed_in_at": laravel::now().timestamp().as_second()}))
        .await
        .assert_redirect_to("/");
    app.get("/api/v1/contributors/Renamed")
        .await
        .assert_not_found();
    app.get("/api/v1/contributors/Renamed/revisions")
        .await
        .assert_not_found();
    let anonymised = format!("deleted-{}", &author.public_id.to_string()[24..]);
    app.get(format!("/api/v1/contributors/{anonymised}"))
        .await
        .assert_ok()
        .assert_json_path("username", &anonymised);
    app.get(format!("/api/v1/contributors/{anonymised}/revisions"))
        .await
        .assert_ok()
        .assert_json_count_at("revisions", 1)
        .assert_json_path("revisions.0.record.id", &park)
        .assert_json_path("revisions.0.author", &anonymised);
    app.get(format!("/api/v1/parks/{park}/revisions"))
        .await
        .assert_ok()
        .assert_json_path("revisions.0.author", anonymised);
    app.assert_database_count("revisions", 1).await;
    Ok(())
}
