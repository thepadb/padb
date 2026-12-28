use app::models::{
    Area, CURRENT_TERMS_VERSION, Park, RecordType, Revision, RevisionState, Role, Show, User,
};
use laravel::db;
use laravel::hash::Password;
use laravel::model::create;
use laravel::str::uuid7;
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
        terms_version: CURRENT_TERMS_VERSION,
    })
    .await
}

async fn latest_revision(record_type: RecordType, author: &User) -> laravel::Result<Revision> {
    Ok(Revision::query()
        .filter(Revision::record_type.eq(record_type))
        .filter(Revision::contributor_id.eq(author.id))
        .order_by(Revision::id.desc())
        .first()
        .await?
        .expect("a Revision"))
}

fn assert_field_error(session_errors: Option<&Value>, body: Option<Value>, field: &str) -> String {
    let bag = session_errors
        .and_then(|value| value.get("default").or(Some(value)))
        .and_then(Value::as_object)
        .or_else(|| {
            body.as_ref()
                .and_then(|value| value.get("errors"))
                .and_then(Value::as_object)
        })
        .unwrap_or_else(|| {
            panic!(
                "expected validation errors for {field}, session={session_errors:?}, body={body:?}"
            )
        });
    match bag.get(field) {
        Some(Value::String(message)) => message.clone(),
        Some(Value::Array(items)) => items
            .first()
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("expected string error on {field}, got {bag:?}"))
            .to_owned(),
        _ => panic!("expected error on {field}, got {bag:?}"),
    }
}

async fn create_park(
    app: &Application,
    author: &User,
    name: &str,
    areas: &[&str],
) -> laravel::Result<(Revision, Vec<Area>)> {
    let payload = if areas.is_empty() {
        json!({ "name": name, "country": "GB" })
    } else {
        json!({
            "name": name,
            "country": "GB",
            "areas": areas.iter().map(|area| json!({ "name": area })).collect::<Vec<_>>(),
        })
    };
    app.post("/parks")
        .acting_as(author)
        .json(&payload)
        .await
        .assert_status(302);
    let revision = latest_revision(RecordType::Park, author).await?;
    let saved_areas = Area::query()
        .filter(Area::park_id.eq(revision.record_id))
        .order_by(Area::name)
        .get()
        .await?;
    Ok((revision, saved_areas))
}

async fn create_show(
    app: &Application,
    author: &User,
    payload: Value,
) -> laravel::Result<Revision> {
    app.post("/shows")
        .acting_as(author)
        .json(&payload)
        .await
        .assert_status(302);
    latest_revision(RecordType::Show, author).await
}

#[laravel::test]
async fn approved_contributor_creates_and_edits_show_live(app: Application) -> laravel::Result<()> {
    let author = contributor("show-author", Role::Contributor, true).await?;
    let (park_rev, areas) =
        create_park(&app, &author, "Stage World", &["Main Square", "Lakeside"]).await?;
    let park_id = park_rev.record_id;
    let main_square = areas.iter().find(|a| a.name == "Main Square").unwrap();
    let lakeside = areas.iter().find(|a| a.name == "Lakeside").unwrap();

    let response = app
        .post("/shows")
        .acting_as(&author)
        .json(json!({
            "park": park_id.to_string(),
            "area": main_square.id.to_string(),
            "name": "Stunt Spectacular",
            "status": "operating",
            "began": "2018-05",
        }))
        .await;
    response.assert_status(302);
    let show_rev = latest_revision(RecordType::Show, &author).await?;
    let show_id = show_rev.record_id;
    assert_eq!(show_rev.state, RevisionState::Accepted);
    response.assert_redirect_to(format!("/shows/{show_id}"));

    // Public API returns 200 with shared shape.
    let api_show = app.get(format!("/api/v1/shows/{show_id}")).await;
    api_show.assert_ok();
    let body: Value = serde_json::from_str(&api_show.text()).unwrap();
    assert_eq!(body["name"], "Stunt Spectacular");
    assert_eq!(body["park"]["id"], park_id.to_string());
    assert_eq!(body["area"]["id"], main_square.id.to_string());
    assert_eq!(body["status_history"][0]["status"], "operating");
    assert_eq!(body["status_history"][0]["began"], "2018-05");
    assert_eq!(body["name_history"][0]["name"], "Stunt Spectacular");

    // Wrong kind routes return 404; malformed IDs return 400.
    app.get(format!("/api/v1/rides/{show_id}"))
        .await
        .assert_status(404);
    app.get(format!("/api/v1/shows/{park_id}"))
        .await
        .assert_status(404);
    app.get("/api/v1/shows/not-a-uuid").await.assert_status(400);
    app.get("/api/v1/shows/not-a-uuid/revisions")
        .await
        .assert_status(400);

    // Rename Show, update Area, update Status.
    let show = Show::find(show_id).await?.unwrap();
    app.post(format!("/shows/{show_id}/name"))
        .acting_as(&author)
        .json(json!({
            "name": "Stunt Spectacular Live",
            "operation": "rename",
            "first_used": "2024",
            "version": show.version.to_string(),
        }))
        .await
        .assert_status(302);

    let show = Show::find(show_id).await?.unwrap();
    app.post(format!("/shows/{show_id}/details"))
        .acting_as(&author)
        .json(json!({
            "area": lakeside.id.to_string(),
            "version": show.version.to_string(),
        }))
        .await
        .assert_status(302);

    // Moving a Show to another Park is refused.
    let (other_park, _) = create_park(&app, &author, "Other Park", &[]).await?;
    let show = Show::find(show_id).await?.unwrap();
    let move_resp = app
        .post(format!("/shows/{show_id}/details"))
        .acting_as(&author)
        .json(json!({
            "park": other_park.record_id.to_string(),
            "version": show.version.to_string(),
        }))
        .await;
    move_resp.assert_status(422);
    let body: Value = serde_json::from_str(&move_resp.text()).unwrap();
    let err = assert_field_error(move_resp.session("errors"), Some(body), "park");
    assert!(err.contains("Park"), "got: {err}");

    let updated: Value =
        serde_json::from_str(&app.get(format!("/api/v1/shows/{show_id}")).await.text()).unwrap();
    assert_eq!(updated["name"], "Stunt Spectacular Live");
    assert_eq!(updated["area"]["id"], lakeside.id.to_string());
    assert_eq!(updated["name_history"].as_array().unwrap().len(), 2);

    // Revisions endpoint returns shared public shape.
    let revs = app.get(format!("/api/v1/shows/{show_id}/revisions")).await;
    revs.assert_ok();
    let rev_body: Value = serde_json::from_str(&revs.text()).unwrap();
    assert_eq!(rev_body["revisions"].as_array().unwrap().len(), 3);

    Ok(())
}

#[laravel::test]
async fn pending_show_accept_reject_and_superseded_histories(
    app: Application,
) -> laravel::Result<()> {
    let trusted = contributor("trusted-mod", Role::Moderator, true).await?;
    let novice = contributor("novice-contrib", Role::Contributor, false).await?;
    let (park_rev, _) = create_park(&app, &trusted, "Review Park", &[]).await?;
    let park_id = park_rev.record_id;

    // Novice creates a Pending Show.
    let create_resp = app
        .post("/shows")
        .acting_as(&novice)
        .json(json!({
            "park": park_id.to_string(),
            "name": "Night Parade",
            "status": "operating",
            "began": "2020",
        }))
        .await;
    create_resp.assert_redirect_to("/settings?created=show#your-revisions");
    let pending_rev = latest_revision(RecordType::Show, &novice).await?;
    let show_id = pending_rev.record_id;
    assert_eq!(pending_rev.state, RevisionState::Pending);
    assert!(Show::find(show_id).await?.is_none());

    // Appears in review queue and "Your Revisions".
    let queue = app.get("/review").acting_as(&trusted).await;
    queue.assert_ok();
    assert!(queue.text().contains("Night Parade"));
    let settings = app.get("/settings").acting_as(&novice).await;
    settings.assert_ok();
    assert!(settings.text().contains("Night Parade"));

    // Moderator accepts the Pending Show -> goes live.
    app.post(format!("/revisions/{}/accept", pending_rev.id))
        .acting_as(&trusted)
        .await
        .assert_status(302);
    assert!(Show::find(show_id).await?.is_some());

    // Novice submits Pending Name History and Status History edits, then trusted supersedes them.
    let show = Show::find(show_id).await?.unwrap();
    app.post(format!("/shows/{show_id}/name-history"))
        .acting_as(&novice)
        .json(json!({
            "name_history": [
                { "name": "Evening Parade", "first_used": "2019" },
                { "name": "Night Parade", "first_used": "2020" }
            ],
            "version": show.version.to_string(),
        }))
        .await
        .assert_status(302);
    let pending_name_rev = latest_revision(RecordType::Show, &novice).await?;
    assert_eq!(pending_name_rev.state, RevisionState::Pending);

    app.post(format!("/shows/{show_id}/status-history"))
        .acting_as(&novice)
        .json(json!({
            "status_history": [
                { "status": "operating", "began": "2020" },
                { "status": "refurbishing", "began": "2024" }
            ],
            "version": show.version.to_string(),
        }))
        .await
        .assert_status(302);
    let pending_status_rev = latest_revision(RecordType::Show, &novice).await?;
    assert_eq!(pending_status_rev.state, RevisionState::Pending);

    // Trusted edits both histories live -> supersedes novice's pending revisions.
    app.post(format!("/shows/{show_id}/name-history"))
        .acting_as(&trusted)
        .json(json!({
            "name_history": [
                { "name": "Twilight Parade", "first_used": "2018" },
                { "name": "Night Parade", "first_used": "2020" }
            ],
            "version": show.version.to_string(),
        }))
        .await
        .assert_status(302);
    let show = Show::find(show_id).await?.unwrap();
    app.post(format!("/shows/{show_id}/status-history"))
        .acting_as(&trusted)
        .json(json!({
            "status_history": [
                { "status": "operating", "began": "2020" },
                { "status": "closed", "began": "2025" }
            ],
            "version": show.version.to_string(),
        }))
        .await
        .assert_status(302);

    // Accepting the superseded pending revisions records superseded_fields and preserves trusted's edits.
    app.post(format!("/revisions/{}/accept", pending_name_rev.id))
        .acting_as(&trusted)
        .await
        .assert_status(302);
    app.post(format!("/revisions/{}/accept", pending_status_rev.id))
        .acting_as(&trusted)
        .await
        .assert_status(302);

    let accepted_name = Revision::find(pending_name_rev.id).await?.unwrap();
    assert!(
        accepted_name
            .superseded_fields
            .0
            .contains(&"name_history".to_owned())
    );
    let accepted_status = Revision::find(pending_status_rev.id).await?.unwrap();
    assert!(
        accepted_status
            .superseded_fields
            .0
            .contains(&"status_history".to_owned())
    );

    let current: Value =
        serde_json::from_str(&app.get(format!("/api/v1/shows/{show_id}")).await.text()).unwrap();
    assert_eq!(current["name_history"][0]["name"], "Twilight Parade");
    assert_eq!(current["status_history"][1]["status"], "closed");

    Ok(())
}

#[laravel::test]
async fn removing_and_admin_deleting_show(app: Application) -> laravel::Result<()> {
    let admin = contributor("show-admin", Role::Admin, true).await?;
    let (park_rev, _) = create_park(&app, &admin, "Removal Park", &[]).await?;
    let park_id = park_rev.record_id;

    let rev1 = create_show(
        &app,
        &admin,
        json!({ "park": park_id.to_string(), "name": "Water Show" }),
    )
    .await?;
    let show1 = rev1.record_id;

    // Rejecting Accepted creation removes the Show -> 410 on web & API.
    app.post(format!("/revisions/{}/reject", rev1.id))
        .acting_as(&admin)
        .json(json!({ "reason": "Duplicate" }))
        .await
        .assert_status(302);

    let api_410 = app.get(format!("/api/v1/shows/{show1}")).await;
    api_410.assert_status(410);
    let body: Value = serde_json::from_str(&api_410.text()).unwrap();
    assert_eq!(body["error"], "This Show was removed.");
    assert!(body["removed_at"].as_str().is_some());

    app.get(format!("/shows/{show1}")).await.assert_status(410);
    app.get(format!("/api/v1/shows/{show1}/revisions"))
        .await
        .assert_ok();

    // Admin Delete command erases the Show and its Revisions' contents.
    let rev2 = create_show(
        &app,
        &admin,
        json!({ "park": park_id.to_string(), "name": "Fireworks" }),
    )
    .await?;
    let show2 = rev2.record_id;
    app.command(&format!(
        "delete-show {show2} --as show-admin --reason \"Test deletion\""
    ))
    .await
    .assert_successful();
    assert!(Show::find(show2).await?.is_none());
    app.get(format!("/api/v1/shows/{show2}"))
        .await
        .assert_status(410);
    let erased = Revision::find(rev2.id).await?.unwrap();
    assert!(erased.erased_at.is_some());
    assert!(erased.changes.0.is_empty());

    Ok(())
}

#[laravel::test]
async fn park_area_removal_and_park_rejection_refused_when_shows_exist(
    app: Application,
) -> laravel::Result<()> {
    let mod_user = contributor("guard-mod", Role::Moderator, true).await?;
    let (park_rev, areas) = create_park(
        &app,
        &mod_user,
        "Guarded Park",
        &["Theatre District", "Plazas"],
    )
    .await?;
    let park_id = park_rev.record_id;
    let theatre = areas.iter().find(|a| a.name == "Theatre District").unwrap();
    let plazas = areas.iter().find(|a| a.name == "Plazas").unwrap();

    let show_rev = create_show(
        &app,
        &mod_user,
        json!({
            "park": park_id.to_string(),
            "area": theatre.id.to_string(),
            "name": "Magic Revue",
        }),
    )
    .await?;

    // Removing the Area tagged by a Show is refused, naming both Area and Show, and writes nothing.
    let park = Park::find(park_id).await?.unwrap();
    let area_resp = app
        .post(format!("/parks/{park_id}/areas"))
        .acting_as(&mod_user)
        .json(json!({
            "areas": [{ "id": plazas.id.to_string(), "name": "Plazas Renamed" }],
            "version": park.version.to_string(),
        }))
        .await;
    area_resp.assert_status(422);
    let body: Value = serde_json::from_str(&area_resp.text()).unwrap();
    let err = assert_field_error(area_resp.session("errors"), Some(body), "areas");
    assert!(
        err.contains("Theatre District"),
        "expected Area name in: {err}"
    );
    assert!(err.contains("Magic Revue"), "expected Show name in: {err}");
    // Nothing was written: Theatre District still exists and Plazas was not renamed.
    let still_theatre = Area::find(theatre.id).await?;
    assert!(still_theatre.is_some());
    assert_eq!(Area::find(plazas.id).await?.unwrap().name, "Plazas");

    // The database itself refuses deleting the areas row (no cascade).
    let theatre_id = theatre.id;
    let db_err = db::query!("DELETE FROM areas WHERE id = {theatre_id}")
        .statement()
        .await
        .expect_err("database must refuse deleting an areas row tagged by a Show");
    assert!(
        db_err.to_string().contains("shows_area_id_fkey")
            || db_err.to_string().to_lowercase().contains("foreign key"),
        "expected foreign key violation, got: {db_err}"
    );

    // Rejecting the Park's Accepted creation while it has Shows is refused, naming the Shows.
    let reject_park = app
        .post(format!("/revisions/{}/reject", park_rev.id))
        .acting_as(&mod_user)
        .json(json!({ "reason": "Remove park" }))
        .await;
    reject_park.assert_status(422);
    let body: Value = serde_json::from_str(&reject_park.text()).unwrap();
    let err = assert_field_error(reject_park.session("errors"), Some(body), "revision");
    assert!(err.contains("Magic Revue"), "expected Show name in: {err}");
    assert!(Park::find(park_id).await?.is_some());

    // After removing the Show, the Park can be removed.
    app.post(format!("/revisions/{}/reject", show_rev.id))
        .acting_as(&mod_user)
        .json(json!({ "reason": "Remove show" }))
        .await
        .assert_status(302);
    app.post(format!("/revisions/{}/reject", park_rev.id))
        .acting_as(&mod_user)
        .json(json!({ "reason": "Remove park" }))
        .await
        .assert_status(302);
    assert!(Park::find(park_id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn api_lists_shows_with_park_filter_and_cursor_paging(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("list-author", Role::Contributor, true).await?;
    let (park1, _) = create_park(&app, &author, "Park One", &[]).await?;
    let (park2, _) = create_park(&app, &author, "Park Two", &[]).await?;

    let s1 = create_show(
        &app,
        &author,
        json!({ "park": park1.record_id.to_string(), "name": "Alpha Show" }),
    )
    .await?;
    let s2 = create_show(
        &app,
        &author,
        json!({ "park": park1.record_id.to_string(), "name": "Beta Show" }),
    )
    .await?;
    let s3 = create_show(
        &app,
        &author,
        json!({ "park": park2.record_id.to_string(), "name": "Gamma Show" }),
    )
    .await?;

    // Filter by park.
    let filtered: Value = serde_json::from_str(
        &app.get(format!("/api/v1/shows?park={}", park1.record_id))
            .await
            .text(),
    )
    .unwrap();
    let names: Vec<&str> = filtered["shows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["Alpha Show", "Beta Show"]);
    assert!(filtered["next"].is_null());

    // Cursor paging.
    let page1: Value =
        serde_json::from_str(&app.get("/api/v1/shows?limit=2").await.text()).unwrap();
    assert_eq!(page1["shows"].as_array().unwrap().len(), 2);
    let cursor = page1["next"].as_str().expect("next cursor");
    assert_eq!(cursor, s2.record_id.to_string());

    let page2: Value = serde_json::from_str(
        &app.get(format!("/api/v1/shows?limit=2&after={cursor}"))
            .await
            .text(),
    )
    .unwrap();
    assert_eq!(page2["shows"].as_array().unwrap().len(), 1);
    assert_eq!(page2["shows"][0]["id"], s3.record_id.to_string());
    assert!(page2["next"].is_null());

    // Browse endpoints report has_shows and list park's shows.
    let browse_parks: Value = serde_json::from_str(&app.get("/browse/parks").await.text()).unwrap();
    let p1 = browse_parks["parks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == park1.record_id.to_string())
        .unwrap();
    assert_eq!(p1["has_shows"], true);

    let browse_shows: Value = serde_json::from_str(
        &app.get(format!("/browse/parks/{}/shows", park1.record_id))
            .await
            .text(),
    )
    .unwrap();
    assert_eq!(browse_shows["shows"].as_array().unwrap().len(), 2);
    assert_eq!(browse_shows["shows"][0]["id"], s1.record_id.to_string());

    Ok(())
}
