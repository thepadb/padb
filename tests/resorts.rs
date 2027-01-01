use app::models::{RecordType, Revision, Role, User};
use laravel::hash::Password;
use laravel::model::create;
use laravel::str::{Uuid, uuid7};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn contributor(username: &str, role: Role, passed: bool) -> laravel::Result<User> {
    create!(User {
        public_id: uuid7(),
        name: "",
        email: format!("{username}@example.com"),
        username,
        password: Password::from("a long test password"),
        role,
        review_passed_at: passed.then(laravel::now),
        email_verified_at: laravel::now(),
        terms_accepted_at: laravel::now(),
        terms_version: "2026-12-01",
    })
    .await
}

async fn latest(user: &User) -> laravel::Result<Revision> {
    Ok(Revision::query()
        .filter(Revision::contributor_id.eq(user.id))
        .order_by(Revision::id.desc())
        .first()
        .await?
        .expect("a submitted Revision"))
}

async fn create_record(
    app: &Application,
    user: &User,
    path: &str,
    name: &str,
    country: &str,
) -> laravel::Result<Revision> {
    app.post(path)
        .acting_as(user)
        .form([("name", name), ("country", country)])
        .await
        .assert_redirect();
    latest(user).await
}

async fn set_resort(app: &Application, editor: &User, park: Uuid, resort: &str, version: &str) {
    app.post(format!("/parks/{park}/resort"))
        .acting_as(editor)
        .form([("resort_id", resort), ("version", version)])
        .await
        .assert_redirect_to(format!("/parks/{park}"));
}

#[laravel::test]
async fn destinations_page_whole_resorts_and_standalone_parks(
    app: Application,
) -> laravel::Result<()> {
    app.get("/api/v1/destinations")
        .await
        .assert_ok()
        .assert_exact_json(json!({"destinations": [], "next": null}));
    let admin = contributor("Admin", Role::Admin, true).await?;
    let resort = create_record(&app, &admin, "/resorts", "Resort", "GB-ENG")
        .await?
        .record_id;
    let standalone = create_record(&app, &admin, "/parks", "Standalone", "GB-ENG")
        .await?
        .record_id;
    create_record(&app, &admin, "/parks", "Irish Park", "IE").await?;
    let first = create_record(&app, &admin, "/parks", "First Park", "GB-ENG")
        .await?
        .record_id;
    let second = create_record(&app, &admin, "/parks", "Second Park", "GB-ENG")
        .await?
        .record_id;
    let removed_park = create_record(&app, &admin, "/parks", "Removed Park", "GB-ENG")
        .await?
        .record_id;
    let removed_resort = create_record(&app, &admin, "/resorts", "Removed Resort", "GB-ENG")
        .await?
        .record_id;
    for park in [first, second, removed_park] {
        set_resort(&app, &admin, park, &resort.to_string(), "0").await;
    }
    app.command(&format!("delete-park {removed_park} --as Admin"))
        .await
        .assert_successful();
    app.command(&format!("delete-resort {removed_resort} --as Admin"))
        .await
        .assert_successful();

    app.get("/api/v1/destinations")
        .await
        .assert_ok()
        .assert_json_count_at("destinations", 3);
    let response = app.get("/api/v1/destinations?country=GB-ENG&limit=1").await;
    response.assert_ok().assert_json_count_at("destinations", 1);
    let body: Value = serde_json::from_str(&response.text())?;
    assert_eq!(body["next"], json!(resort));
    assert_eq!(body["destinations"][0]["type"], "resort");
    assert_eq!(body["destinations"][0]["id"], json!(resort));
    let parks = body["destinations"][0]["parks"].as_array().unwrap();
    assert_eq!(
        parks.iter().map(|park| &park["id"]).collect::<Vec<_>>(),
        [&json!(first), &json!(second)]
    );
    let response = app
        .get(format!(
            "/api/v1/destinations?country=GB-ENG&limit=1&after={resort}"
        ))
        .await;
    response.assert_ok().assert_json_count_at("destinations", 1);
    let body: Value = serde_json::from_str(&response.text())?;
    assert_eq!(body["destinations"][0]["type"], "park");
    assert_eq!(body["destinations"][0]["id"], json!(standalone));
    assert_eq!(body["destinations"][0].get("resort"), Some(&Value::Null));
    assert!(body["next"].is_null());
    for query in [
        "country=XX",
        "country=",
        "country=GB-ENG&country=IE",
        "limit=0",
        "limit=101",
        "after=invalid",
    ] {
        app.get(format!("/api/v1/destinations?{query}"))
            .await
            .assert_status(400);
    }
    Ok(())
}

#[laravel::test]
async fn resort_creation_and_history_edits_follow_review(app: Application) -> laravel::Result<()> {
    let author = contributor("Author", Role::Contributor, false).await?;
    let moderator = contributor("Moderator", Role::Moderator, true).await?;
    let response = app.get("/resorts/new").acting_as(&author).await;
    assert_eq!(
        response.assert_ok().assert_inertia().page().component,
        "Resorts/New"
    );
    app.post("/resorts")
        .acting_as(&author)
        .json(json!({"name": " ", "country": "GB-ENG"}))
        .await
        .assert_unprocessable();
    app.get("/api/v1/resorts")
        .await
        .assert_ok()
        .assert_exact_json(json!({"resorts": [], "next": null}));

    app.post("/resorts")
        .acting_as(&author)
        .json(
            json!({"name_history": [{"name": "Old Resort", "first_used": "1990"}],
            "country": "GB-ENG", "status_history": [{"status": "operating", "began": "1990"}]}),
        )
        .await
        .assert_redirect_to("/settings?created=resort#your-revisions");
    let creation = latest(&author).await?;
    assert_eq!(creation.record_type, RecordType::Resort);
    let resort = creation.record_id;
    app.get(format!("/api/v1/resorts/{resort}"))
        .await
        .assert_status(404);
    app.post(format!("/revisions/{}/accept", creation.id))
        .acting_as(&moderator)
        .await
        .assert_redirect_to("/review");

    let page = format!("/resorts/{resort}-old-resort");
    let response = app.get(&page).await;
    let props = response.assert_ok().assert_inertia();
    assert_eq!(props.page().component, "Resorts/Show");
    props
        .equals("resort.name_history.0.name", "Old Resort")
        .equals("resort.status_history.0.began", "1990")
        .has_count("parks", 0);
    app.post(format!("{page}/name"))
        .acting_as(&author)
        .form([
            ("name", "New Resort"),
            ("operation", "rename"),
            ("first_used", "2020"),
            ("version", "0"),
        ])
        .await
        .assert_redirect_to(&page);
    let rename = latest(&author).await?;
    app.get(&page)
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("pending_revisions", 1)
        .equals("resort.name", "Old Resort");
    app.post(format!("/revisions/{}/accept", rename.id))
        .acting_as(&moderator)
        .await
        .assert_redirect_to("/review");

    for (field, data) in [
        ("country", json!({"country": "IE", "version": "1"})),
        (
            "status",
            json!({"status": "closed", "operation": "add", "began": "2021", "version": "2"}),
        ),
        (
            "name-history",
            json!({"name_history": [{"name": "New Resort"}], "version": "3"}),
        ),
        (
            "status-history",
            json!({"status_history": [], "version": "4"}),
        ),
    ] {
        app.post(format!("{page}/{field}"))
            .acting_as(&moderator)
            .json(data)
            .await
            .assert_redirect_to(&page);
    }
    app.post(format!("{page}/country"))
        .acting_as(&moderator)
        .json(json!({"country": "FR", "version": "1"}))
        .await
        .assert_unprocessable();
    app.get(format!("/api/v1/resorts/{resort}")).await.assert_ok()
        .assert_exact_json(json!({"id": resort, "name": "New Resort", "country": "IE",
            "name_history": [{"name": "New Resort", "first_used": null}], "status_history": [], "operator_history": [], "parks": [], "hotels": [], "districts": []}));
    app.get(format!("/api/v1/resorts/{resort}/revisions"))
        .await
        .assert_ok()
        .assert_json_count_at("revisions", 6);
    Ok(())
}

#[laravel::test]
async fn resort_operator_history_is_published_only_after_review(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Author", Role::Contributor, false).await?;
    let moderator = contributor("Moderator", Role::Moderator, true).await?;
    let resort = create_record(&app, &moderator, "/resorts", "Lakeside", "GB-ENG")
        .await?
        .record_id;
    let first = create_record(&app, &moderator, "/operators", "First Operator", "GB-ENG").await?;
    let second = create_record(&app, &moderator, "/operators", "Second Operator", "GB-ENG").await?;
    let page = format!("/resorts/{resort}-lakeside");
    let api = format!("/api/v1/resorts/{resort}");
    let edit = format!("{page}/operator-history");
    let history = json!([
        {"operator": first.record_id, "took_over": null},
        {"operator": second.record_id, "took_over": "2001-05"},
        {"operator": first.record_id, "took_over": "2005"}
    ]);
    let published = json!([
        {"operator": {"id": first.record_id, "name": "First Operator"}, "took_over": null},
        {"operator": {"id": second.record_id, "name": "Second Operator"}, "took_over": "2001-05"},
        {"operator": {"id": first.record_id, "name": "First Operator"}, "took_over": "2005"}
    ]);

    app.post(&edit)
        .json(json!({"version": "0", "operator_history": history}))
        .await
        .assert_redirect();
    app.post(&edit)
        .acting_as(&author)
        .json(json!({"version": "0", "operator_history": [{"operator": uuid7()}]}))
        .await
        .assert_unprocessable()
        .assert_json_path("errors.operator_history.0", "Choose an existing Operator.");
    app.post(&edit)
        .acting_as(&author)
        .json(json!({"version": "0", "operator_history": history}))
        .await
        .assert_redirect_to(&page);
    let revision = latest(&author).await?;
    app.get(&page)
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("pending_revisions", 1)
        .has_count("resort.operator_history", 0)
        .has_count("operators", 2);
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("operator_history", json!([]));
    app.post(format!("/revisions/{}/accept", revision.id))
        .acting_as(&moderator)
        .await
        .assert_redirect_to("/review");
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("operator_history", published.clone());
    app.get(&page)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("resort.operator_history", published)
        .has_count("operators", 0);

    app.post(format!("/revisions/{}/reject", first.id))
        .acting_as(&moderator)
        .json(json!({"reason": "Duplicate"}))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "errors.revision.0",
            "These Resorts still name this Operator in their Operator History: Lakeside. Take it out of their Operator History first.",
        );

    app.post(format!("/revisions/{}/reject", revision.id))
        .acting_as(&moderator)
        .json(json!({"reason": "Incorrect"}))
        .await
        .assert_redirect_to("/review?tab=recent");
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("operator_history", json!([]));
    Ok(())
}

#[laravel::test]
async fn only_resorts_are_paged_and_countries_count_destinations(
    app: Application,
) -> laravel::Result<()> {
    let editor = contributor("Editor", Role::Contributor, true).await?;
    let first = create_record(&app, &editor, "/resorts", "First Resort", "GB-ENG")
        .await?
        .record_id;
    let second = create_record(&app, &editor, "/resorts", "Second Resort", "GB-ENG")
        .await?
        .record_id;
    create_record(&app, &editor, "/resorts", "Irish Resort", "IE").await?;
    let first_park = create_record(&app, &editor, "/parks", "First Park", "GB-ENG")
        .await?
        .record_id;
    let second_park = create_record(&app, &editor, "/parks", "Second Park", "GB-ENG")
        .await?
        .record_id;
    let standalone = create_record(&app, &editor, "/parks", "Standalone Park", "GB-ENG")
        .await?
        .record_id;
    for park in [first_park, second_park] {
        set_resort(&app, &editor, park, &first.to_string(), "0").await;
    }

    let response = app.get("/api/v1/resorts?country=GB-ENG&limit=1").await;
    response.assert_ok().assert_json_count_at("resorts", 1);
    let body: Value = serde_json::from_str(&response.text())?;
    assert_eq!(body["resorts"][0]["id"], first.to_string());
    assert_eq!(body["next"], first.to_string());
    let response = app
        .get(format!(
            "/api/v1/resorts?country=GB-ENG&limit=1&after={first}"
        ))
        .await;
    response.assert_ok().assert_json_count_at("resorts", 1);
    let body: Value = serde_json::from_str(&response.text())?;
    assert_eq!(body["resorts"][0]["id"], second.to_string());
    assert!(body["next"].is_null());
    app.get("/api/v1/resorts?country=XX")
        .await
        .assert_status(400);

    app.get(format!("/api/v1/resorts/{first}"))
        .await
        .assert_ok()
        .assert_json_count_at("parks", 2);
    let response = app.get("/api/v1/parks").await;
    response.assert_ok();
    let body: Value = serde_json::from_str(&response.text())?;
    let parks = body["parks"].as_array().unwrap();
    let linked = parks
        .iter()
        .find(|park| park["id"] == first_park.to_string())
        .unwrap();
    assert_eq!(
        linked["resort"],
        json!({"id": first, "name": "First Resort"})
    );
    let standalone = parks
        .iter()
        .find(|park| park["id"] == standalone.to_string())
        .unwrap();
    assert_eq!(standalone.get("resort"), Some(&Value::Null));
    app.get(format!("/parks/{first_park}-first-park"))
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("resort.slug", "first-resort")
        .has_count("resorts", 2);
    app.get("/api/v1/countries")
        .await
        .assert_ok()
        .assert_exact_json(json!({
            "countries": [{"code": "GB-ENG", "destinations": 3}, {"code": "IE", "destinations": 1}]
        }));
    Ok(())
}

#[laravel::test]
async fn link_and_country_rules_are_rechecked_on_review_and_block_removal(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Author", Role::Contributor, false).await?;
    let editor = contributor("Editor", Role::Contributor, true).await?;
    let moderator = contributor("Moderator", Role::Moderator, true).await?;
    let admin = contributor("Admin", Role::Admin, true).await?;
    let creation = create_record(&app, &editor, "/resorts", "Resort", "GB-ENG").await?;
    let resort = creation.record_id;
    let park = create_record(&app, &editor, "/parks", "Park", "GB-ENG")
        .await?
        .record_id;
    let foreign = create_record(&app, &editor, "/parks", "Foreign Park", "FR")
        .await?
        .record_id;
    let link = format!("/parks/{park}/resort");
    let park_country = format!("/parks/{park}/country");
    let resort_country = format!("/resorts/{resort}/country");
    app.post(format!("/parks/{foreign}/resort"))
        .acting_as(&editor)
        .json(json!({"resort_id": resort, "version": "0"}))
        .await
        .assert_unprocessable();

    set_resort(&app, &author, park, &resort.to_string(), "0").await;
    let pending_link = latest(&author).await?;
    app.post(&resort_country)
        .acting_as(&editor)
        .form([("country", "IE"), ("version", "0")])
        .await
        .assert_redirect();
    app.post(format!("/revisions/{}/accept", pending_link.id))
        .acting_as(&moderator)
        .json(json!({}))
        .await
        .assert_unprocessable();
    app.post(&resort_country)
        .acting_as(&editor)
        .form([("country", "GB-ENG"), ("version", "1")])
        .await
        .assert_redirect();

    app.post(&resort_country)
        .acting_as(&author)
        .form([("country", "IE"), ("version", "2")])
        .await
        .assert_redirect();
    let pending_country = latest(&author).await?;
    app.post(&park_country)
        .acting_as(&author)
        .form([("country", "IE"), ("version", "0")])
        .await
        .assert_redirect();
    let pending_park_country = latest(&author).await?;
    set_resort(&app, &editor, park, &resort.to_string(), "0").await;
    for id in [pending_country.id, pending_park_country.id] {
        app.post(format!("/revisions/{id}/accept"))
            .acting_as(&moderator)
            .json(json!({}))
            .await
            .assert_unprocessable();
    }
    for (path, version) in [(&park_country, "1"), (&resort_country, "2")] {
        app.post(path)
            .acting_as(&editor)
            .json(json!({"country": "IE", "version": version}))
            .await
            .assert_unprocessable();
    }
    let reject = format!("/revisions/{}/reject", creation.id);
    app.post(&reject)
        .acting_as(&moderator)
        .json(json!({"reason": "Duplicate"}))
        .await
        .assert_unprocessable();
    app.command(&format!("delete-resort {resort} --as Admin"))
        .await
        .assert_failed();
    app.post(&link)
        .acting_as(&editor)
        .json(json!({"resort_id": null, "version": "1"}))
        .await
        .assert_redirect_to(format!("/parks/{park}"));
    let response = app.get(format!("/api/v1/parks/{park}")).await;
    response.assert_ok();
    let body: Value = serde_json::from_str(&response.text())?;
    assert_eq!(body.get("resort"), Some(&Value::Null));
    app.post(&reject)
        .acting_as(&moderator)
        .form([("reason", "Duplicate")])
        .await
        .assert_redirect_to("/review?tab=recent");
    app.get(format!("/api/v1/resorts/{resort}"))
        .await
        .assert_status(410);
    let response = app.get(format!("/resorts/{resort}-resort")).await;
    assert_eq!(
        response
            .assert_status(410)
            .assert_inertia()
            .page()
            .component,
        "Resorts/Removed"
    );
    app.get(format!("/api/v1/resorts/{resort}/revisions"))
        .await
        .assert_ok();
    app.get("/api/v1/resorts")
        .await
        .assert_ok()
        .assert_exact_json(json!({"resorts": [], "next": null}));

    let another = create_record(&app, &admin, "/resorts", "Another Resort", "GB-ENG")
        .await?
        .record_id;
    set_resort(&app, &editor, park, &another.to_string(), "2").await;
    app.command(&format!("delete-park {park} --as Admin"))
        .await
        .assert_successful();
    app.command(&format!("delete-resort {another} --as Admin"))
        .await
        .assert_successful();
    app.get(format!("/api/v1/resorts/{another}"))
        .await
        .assert_status(410);
    Ok(())
}
