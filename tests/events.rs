use app::models::{CURRENT_TERMS_VERSION, RecordType, Revision, Role, User};
use laravel::hash::Password;
use laravel::model::create;
use laravel::str::uuid7;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn contributor(username: &str, role: Role) -> laravel::Result<User> {
    create!(User {
        public_id: uuid7(),
        name: "",
        email: format!("{username}@example.com"),
        username,
        password: Password::from("a long test password"),
        role,
        review_passed_at: (role != Role::Contributor).then(laravel::now),
        email_verified_at: laravel::now(),
        terms_accepted_at: laravel::now(),
        terms_version: CURRENT_TERMS_VERSION,
    })
    .await
}

async fn latest(author: &User, kind: RecordType) -> laravel::Result<Revision> {
    Ok(Revision::query()
        .filter(Revision::record_type.eq(kind))
        .filter(Revision::contributor_id.eq(author.id))
        .order_by(Revision::id.desc())
        .first()
        .await?
        .expect("a Revision"))
}

async fn park(app: &Application, author: &User, name: &str) -> laravel::Result<Revision> {
    app.post("/parks")
        .acting_as(author)
        .json(json!({"name": name, "country": "GB"}))
        .await
        .assert_status(302);
    latest(author, RecordType::Park).await
}

async fn event(
    app: &Application,
    author: &User,
    park: &Revision,
    name: &str,
    season: &str,
) -> laravel::Result<Revision> {
    app.post("/events")
        .acting_as(author)
        .json(json!({"park": park.record_id, "name": name, "season": season}))
        .await
        .assert_status(302);
    latest(author, RecordType::Event).await
}

#[laravel::test]
async fn live_events_appear_on_the_park_sheet_in_browse_and_in_the_filtered_api(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("editor", Role::TrustedContributor).await?;
    let first_park = park(&app, &author, "First Park").await?;
    let other_park = park(&app, &author, "Other Park").await?;
    let park_id = first_park.record_id;
    app.get(format!("/parks/{park_id}/events/new"))
        .await
        .assert_status(302);
    app.get(format!("/parks/{park_id}/events/new"))
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Events/New")
        .equals("park.name", "First Park");
    app.get(format!("/browse/parks/{park_id}/events"))
        .await
        .assert_ok()
        .assert_json_count_at("events", 0);
    app.get("/api/v1/events")
        .await
        .assert_ok()
        .assert_json_count_at("events", 0);

    let event_id = event(&app, &author, &first_park, "Fright Nights", "halloween")
        .await?
        .record_id;
    let second = event(&app, &author, &first_park, "Spooky Parade", "halloween")
        .await?
        .record_id;
    event(&app, &author, &first_park, "Winter Lights", "winter").await?;
    event(&app, &author, &other_park, "Out of Town", "halloween").await?;
    let history = json!([
        {"name": "Scare Nights", "first_used": "2000"},
        {"name": "Fright Nights", "first_used": "2002-10"}
    ]);
    app.post(format!("/events/{event_id}/name-history"))
        .acting_as(&author)
        .json(json!({"version": "0", "name_history": history}))
        .await
        .assert_redirect_to(format!("/events/{event_id}"));
    app.get(format!("/events/{event_id}"))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Events/Show")
        .equals("event.season", "halloween")
        .equals("version", "1");
    app.get(format!("/parks/{park_id}"))
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("events", 3)
        .equals("events.0.name", "Fright Nights");
    app.get(format!("/browse/parks/{park_id}/events"))
        .await
        .assert_ok()
        .assert_json_count_at("events", 3)
        .assert_json_path("events.0.id", event_id.to_string());
    app.get(format!("/api/v1/events/{event_id}"))
        .await
        .assert_ok()
        .assert_json_path("park.id", park_id.to_string())
        .assert_json_path("name_history", history);
    app.get(format!("/api/v1/events/{event_id}/revisions"))
        .await
        .assert_ok()
        .assert_json_count_at("revisions", 2)
        .assert_json_path("revisions.0.record.type", "event");
    let filtered = format!("/api/v1/events?park={park_id}&season=halloween&limit=1");
    app.get(&filtered)
        .await
        .assert_ok()
        .assert_json_count_at("events", 1)
        .assert_json_path("events.0.id", event_id.to_string())
        .assert_json_path("next", event_id.to_string());
    app.get(format!("{filtered}&after={event_id}"))
        .await
        .assert_ok()
        .assert_json_count_at("events", 1)
        .assert_json_path("events.0.id", second.to_string())
        .assert_json_path("next", Value::Null);
    for suffix in [
        "?park=invalid",
        "?season=festival",
        "?after=invalid",
        "?limit=0",
        "/invalid",
    ] {
        app.get(format!("/api/v1/events{suffix}"))
            .await
            .assert_status(400);
    }
    let unknown = uuid7();
    app.get(format!("/api/v1/events/{unknown}"))
        .await
        .assert_not_found();
    app.get(format!("/api/v1/events/{unknown}/revisions"))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn events_refuse_invalid_edits_and_noncurrent_parks_and_protect_their_park(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("editor", Role::TrustedContributor).await?;
    let pending = contributor("trainee", Role::Contributor).await?;
    let moderator = contributor("moderator", Role::Moderator).await?;
    let park = park(&app, &author, "Live Park").await?;
    let other_park = self::park(&app, &author, "Other Park").await?;
    let pending_park = self::park(&app, &pending, "Pending Park").await?;
    let removed_park = self::park(&app, &author, "Removed Park").await?;
    app.post(format!("/revisions/{}/reject", removed_park.id))
        .acting_as(&moderator)
        .form([("reason", "Duplicate")])
        .await
        .assert_status(302);
    for unavailable in [uuid7(), pending_park.record_id, removed_park.record_id] {
        app.post("/events")
            .acting_as(&author)
            .json(json!({"park": unavailable, "name": "Cannot create", "season": "easter"}))
            .await
            .assert_unprocessable()
            .assert_json_path("errors.park.0", "Choose an existing Park.");
    }
    let revision = event(&app, &author, &park, "Easter Hunt", "easter").await?;
    let id = revision.record_id;
    for park in [json!(other_park.record_id), Value::Null] {
        app.post(format!("/events/{id}/details"))
            .acting_as(&author)
            .json(json!({"park": park, "season": "spring", "version": "0"}))
            .await
            .assert_unprocessable();
    }
    for (path, payload) in [
        ("details", json!({"season": "not-a-season", "version": "0"})),
        ("details", json!({"season": "winter", "version": "9"})),
        ("name-history", json!({"name_history": [], "version": "0"})),
    ] {
        app.post(format!("/events/{id}/{path}"))
            .acting_as(&author)
            .json(payload)
            .await
            .assert_unprocessable();
    }
    let refused = app
        .post(format!("/revisions/{}/reject", park.id))
        .acting_as(&moderator)
        .json(json!({"reason": "Duplicate Park"}))
        .await;
    refused.assert_unprocessable();
    assert!(
        refused
            .text()
            .contains("This Park still has Events: Easter Hunt.")
    );
    app.get(format!("/api/v1/events/{id}"))
        .await
        .assert_ok()
        .assert_json_path("season", "easter");
    Ok(())
}

#[laravel::test]
async fn pending_events_and_edits_are_reviewed_and_keep_superseded_name_history(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("trainee", Role::Contributor).await?;
    let moderator = contributor("moderator", Role::Moderator).await?;
    let park = park(&app, &moderator, "Live Park").await?;
    let creation = event(&app, &author, &park, "Fright Nights", "halloween").await?;
    let id = creation.record_id;
    let api = format!("/api/v1/events/{id}");
    app.get(&api).await.assert_not_found();
    app.get("/settings?created=event")
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("pending_creation_type", "event")
        .equals("revisions.revisions.0.record.name", "Fright Nights");
    app.get("/review")
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.record_type", "event")
        .equals("revisions.0.record_name", "Fright Nights");
    app.post(format!("/revisions/{}/accept", creation.id))
        .acting_as(&moderator)
        .await
        .assert_status(302);
    app.get("/review?tab=recent")
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.record_type", "event");
    app.get(&api).await.assert_ok();

    let season = format!("/events/{id}/details");
    app.post(&season)
        .acting_as(&author)
        .form([("version", "0"), ("season", "autumn")])
        .await
        .assert_status(302);
    let edit = latest(&author, RecordType::Event).await?;
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("season", "halloween");
    app.post(format!("/revisions/{}/accept", edit.id))
        .acting_as(&moderator)
        .await
        .assert_status(302);
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("season", "autumn");
    app.post(format!("/revisions/{}/reject", edit.id))
        .acting_as(&moderator)
        .form([("reason", "Wrong Season")])
        .await
        .assert_status(302);
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("season", "halloween");

    let name = format!("/events/{id}/name");
    app.post(&name)
        .acting_as(&author)
        .form([
            ("version", "2"),
            ("name", "Pending Name"),
            ("operation", "rename"),
        ])
        .await
        .assert_status(302);
    let pending_name = latest(&author, RecordType::Event).await?;
    app.post(&name)
        .acting_as(&moderator)
        .form([
            ("version", "2"),
            ("name", "Renamed Nights"),
            ("operation", "rename"),
        ])
        .await
        .assert_status(302);
    app.post(format!("/revisions/{}/accept", pending_name.id))
        .acting_as(&moderator)
        .await
        .assert_status(302);
    app.get(format!("{api}/revisions"))
        .await
        .assert_ok()
        .assert_json_path(
            "revisions.1.superseded_fields",
            json!(["name", "name_history"]),
        );
    app.post(format!("/revisions/{}/reject", pending_name.id))
        .acting_as(&moderator)
        .form([("reason", "Superseded")])
        .await
        .assert_status(302);
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("name_history.1.name", "Renamed Nights");
    app.get("/review?tab=rejected")
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.record_type", "event");

    app.post(format!("/revisions/{}/reject", creation.id))
        .acting_as(&moderator)
        .form([("reason", "Duplicate")])
        .await
        .assert_status(302);
    app.get(&api)
        .await
        .assert_status(410)
        .assert_json_path("error", "This Event was removed.");
    app.get(format!("/events/{id}"))
        .await
        .assert_status(410)
        .assert_inertia()
        .component("Events/Removed");
    app.get(format!("{api}/revisions")).await.assert_ok();
    app.assert_database_empty("event_names").await;
    Ok(())
}

#[laravel::test]
async fn accepting_a_pending_event_refuses_a_park_removed_in_the_meantime(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("trainee", Role::Contributor).await?;
    let moderator = contributor("moderator", Role::Moderator).await?;
    let park = park(&app, &moderator, "Live Park").await?;
    let creation = event(&app, &author, &park, "Pending Festival", "summer").await?;
    app.post(format!("/revisions/{}/reject", park.id))
        .acting_as(&moderator)
        .form([("reason", "Duplicate Park")])
        .await
        .assert_status(302);
    app.post(format!("/revisions/{}/accept", creation.id))
        .acting_as(&moderator)
        .json(json!({}))
        .await
        .assert_unprocessable();
    app.get(format!("/api/v1/events/{}", creation.record_id))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn only_an_admin_can_delete_an_event_and_erase_its_revisions(
    app: Application,
) -> laravel::Result<()> {
    let admin = contributor("admin", Role::Admin).await?;
    contributor("moderator", Role::Moderator).await?;
    let park = park(&app, &admin, "Live Park").await?;
    let creation = event(&app, &admin, &park, "Holiday Parade", "christmas").await?;
    let id = creation.record_id;
    app.command(&format!("delete-event {id} --as moderator"))
        .await
        .assert_failed();
    app.command(&format!("delete-event {id} --as admin --reason Duplicate"))
        .await
        .assert_successful();
    app.get(format!("/api/v1/events/{id}"))
        .await
        .assert_status(410);
    app.get(format!("/api/v1/events/{id}/revisions"))
        .await
        .assert_ok()
        .assert_json_path("revisions.0.author", Value::Null)
        .assert_json_path("revisions.0.record.name", Value::Null);
    Ok(())
}
