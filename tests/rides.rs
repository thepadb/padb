use app::models::{
    Area, CURRENT_TERMS_VERSION, Manufacturer, Park, RecordType, Revision, RevisionState, Ride,
    Role, User,
};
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
        json!({ "name": name, "country": "GB-ENG" })
    } else {
        json!({
            "name": name,
            "country": "GB-ENG",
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

async fn create_ride(
    app: &Application,
    author: &User,
    payload: Value,
) -> laravel::Result<Revision> {
    app.post("/rides")
        .acting_as(author)
        .json(&payload)
        .await
        .assert_status(302);
    latest_revision(RecordType::Ride, author).await
}

#[laravel::test]
async fn accepting_a_ride_edit_skips_the_model_if_its_manufacturer_was_superseded(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("editor", Role::Contributor, true).await?;
    let pending_author = contributor("new-editor", Role::Contributor, false).await?;
    let reviewer = contributor("moderator", Role::Moderator, true).await?;
    let (park, _) = create_park(&app, &author, "Test Park", &[]).await?;
    let maker = create_manufacturer(&app, &author, "Model Foundry").await?;
    let replacement = create_manufacturer(&app, &author, "Replacement Foundry").await?;
    app.post("/ride-models")
        .acting_as(&author)
        .json(json!({ "name": "Compact Coaster", "manufacturer": maker.record_id }))
        .await
        .assert_status(302);
    let model = latest_revision(RecordType::RideModel, &author).await?;
    let ride = create_ride(
        &app,
        &author,
        json!({ "park": park.record_id, "name": "Coaster", "category": "coaster" }),
    )
    .await?;
    let details = format!("/rides/{}/details", ride.record_id);
    app.post(&details)
        .acting_as(&pending_author)
        .json(json!({ "version": "0", "ride_model": model.record_id, "min_height_cm": 120 }))
        .await
        .assert_status(302);
    let pending = latest_revision(RecordType::Ride, &pending_author).await?;
    assert_eq!(pending.state, RevisionState::Pending);
    app.post(&details)
        .acting_as(&author)
        .json(json!({ "version": "0", "manufacturer": replacement.record_id }))
        .await
        .assert_status(302);

    app.post(format!("/revisions/{}/accept", pending.id))
        .acting_as(&reviewer)
        .await
        .assert_redirect_to("/review");
    let accepted = Revision::find_or_fail(pending.id).await?;
    assert_eq!(accepted.state, RevisionState::Accepted);
    assert_eq!(accepted.superseded_fields.0, ["manufacturer", "ride_model"]);
    let current = Ride::find_or_fail(ride.record_id).await?;
    assert_eq!(current.manufacturer_id, Some(replacement.record_id));
    assert_eq!(current.ride_model_id, None);
    assert_eq!(current.min_height_cm, Some(120));
    Ok(())
}

async fn create_manufacturer(
    app: &Application,
    author: &User,
    name: &str,
) -> laravel::Result<Revision> {
    app.post("/manufacturers")
        .acting_as(author)
        .json(json!({ "name": name }))
        .await
        .assert_status(302);
    latest_revision(RecordType::Manufacturer, author).await
}

#[laravel::test]
async fn relocation_is_reviewed_without_changing_the_old_ride(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("relocation_author", Role::Contributor, true).await?;
    let newcomer = contributor("relocation_newcomer", Role::Contributor, false).await?;
    let reviewer = contributor("relocation_reviewer", Role::Moderator, true).await?;
    let (old_park, _) = create_park(&app, &author, "Old Park", &[]).await?;
    let (new_park, _) = create_park(&app, &author, "New Park", &[]).await?;
    let old = create_ride(
        &app,
        &author,
        json!({"park": old_park.record_id, "name": "Old Coaster", "category": "coaster", "status": "operating", "began": "1980"}),
    )
    .await?;
    let old_id = old.record_id;
    let old_api = format!("/api/v1/rides/{old_id}");
    let before = app.get(&old_api).await.json();
    assert_eq!(before.get("relocated_to"), Some(&Value::Null));
    let proposed = create_ride(
        &app,
        &newcomer,
        json!({"park": new_park.record_id, "name": "New Coaster", "category": "coaster", "relocated_from": old_id}),
    )
    .await?;
    let new_id = proposed.record_id;
    assert_eq!(
        proposed.changes.0["relocated_from"]["to"],
        json!({"id": old_id, "name": "Old Coaster"})
    );
    let new_api = format!("/api/v1/rides/{new_id}");
    app.get(&new_api).await.assert_status(404);
    app.get(&old_api)
        .await
        .assert_json_path("relocated_to", Value::Null);

    app.post(format!("/revisions/{}/accept", proposed.id))
        .acting_as(&reviewer)
        .await
        .assert_redirect_to("/review");
    app.get(&old_api)
        .await
        .assert_ok()
        .assert_json_path("relocated_to", json!({"id": new_id, "name": "New Coaster"}))
        .assert_json_path("status_history", before["status_history"].clone());
    app.get(&new_api)
        .await
        .assert_ok()
        .assert_json_path(
            "relocated_from",
            json!({"id": old_id, "name": "Old Coaster"}),
        )
        .assert_json_path("park.id", json!(new_park.record_id));

    let response = app
        .post(format!("/revisions/{}/reject", old.id))
        .acting_as(&reviewer)
        .form([("reason", "still referenced")])
        .await;
    assert!(
        assert_field_error(response.session("errors"), None, "revision").contains("New Coaster")
    );

    app.post(format!("/rides/{new_id}/details"))
        .acting_as(&author)
        .json(json!({"version": "0", "relocated_from": null}))
        .await
        .assert_status(302);
    let correction = latest_revision(RecordType::Ride, &author).await?;
    app.get(&old_api)
        .await
        .assert_json_path("relocated_to", Value::Null);
    app.post(format!("/revisions/{}/reject", correction.id))
        .acting_as(&reviewer)
        .await
        .assert_redirect_to("/review?tab=recent");
    app.get(&new_api)
        .await
        .assert_json_path("relocated_from.id", json!(old_id));
    app.post(format!("/revisions/{}/reject", proposed.id))
        .acting_as(&reviewer)
        .await
        .assert_redirect_to("/review?tab=recent");
    app.get(&old_api)
        .await
        .assert_ok()
        .assert_json_path("relocated_to", Value::Null)
        .assert_json_path("status_history", before["status_history"].clone());
    Ok(())
}

#[laravel::test]
async fn ride_refuses_an_unavailable_relocation_source(app: Application) -> laravel::Result<()> {
    let author = contributor("invalid_relocation_author", Role::Contributor, true).await?;
    let newcomer = contributor("invalid_relocation_newcomer", Role::Contributor, false).await?;
    let reviewer = contributor("invalid_relocation_reviewer", Role::Moderator, true).await?;
    let (old_park, _) = create_park(&app, &author, "Old Park", &[]).await?;
    let (new_park, _) = create_park(&app, &author, "New Park", &[]).await?;
    let old_park = old_park.record_id;
    let new_park = new_park.record_id;
    let pending = create_ride(
        &app,
        &newcomer,
        json!({"park": old_park, "name": "Pending", "category": "flat"}),
    )
    .await?;
    let removed = create_ride(
        &app,
        &author,
        json!({"park": old_park, "name": "Removed", "category": "flat"}),
    )
    .await?;
    let old = create_ride(
        &app,
        &author,
        json!({"park": old_park, "name": "Original", "category": "flat"}),
    )
    .await?;
    let proposal = create_ride(
        &app, &newcomer,
        json!({"park": new_park, "name": "Pending Relocation", "category": "flat", "relocated_from": old.record_id}),
    ).await?;
    let destination = create_ride(
        &app, &author,
        json!({"park": new_park, "name": "Relocated", "category": "flat", "relocated_from": old.record_id}),
    ).await?;
    app.post(format!("/revisions/{}/reject", removed.id))
        .acting_as(&reviewer)
        .await
        .assert_redirect_to("/review?tab=recent");
    for source in [uuid7(), pending.record_id, removed.record_id, old.record_id] {
        let response = app.post("/rides").acting_as(&author)
            .json(json!({"park": new_park, "name": "Invalid", "category": "flat", "relocated_from": source}))
            .await;
        assert_field_error(
            response.session("errors"),
            Some(response.json()),
            "relocated_from",
        );
    }
    let response = app
        .post(format!("/rides/{}/details", destination.record_id))
        .acting_as(&author)
        .json(json!({"version": "0", "relocated_from": destination.record_id}))
        .await;
    assert_field_error(
        response.session("errors"),
        Some(response.json()),
        "relocated_from",
    );
    let response = app
        .post(format!("/revisions/{}/accept", proposal.id))
        .acting_as(&reviewer)
        .form([("unused", "")])
        .await;
    assert_field_error(response.session("errors"), None, "relocated_from");
    app.get(format!("/api/v1/rides/{}", proposal.record_id))
        .await
        .assert_status(404);
    app.get(format!("/api/v1/rides/{}", old.record_id))
        .await
        .assert_json_path("relocated_to.id", json!(destination.record_id));
    Ok(())
}

#[laravel::test]
async fn ride_refuses_circular_relocations(app: Application) -> laravel::Result<()> {
    let author = contributor("circular_relocation_author", Role::Contributor, true).await?;
    let newcomer = contributor("circular_relocation_newcomer", Role::Contributor, false).await?;
    let reviewer = contributor("circular_relocation_reviewer", Role::Moderator, true).await?;
    let (first, _) = create_park(&app, &author, "First Park", &[]).await?;
    let (second, _) = create_park(&app, &author, "Second Park", &[]).await?;
    let (third, _) = create_park(&app, &author, "Third Park", &[]).await?;
    let first_ride = create_ride(
        &app,
        &author,
        json!({"park": first.record_id, "name": "First Ride", "category": "flat"}),
    )
    .await?
    .record_id;
    let second_ride = create_ride(
        &app, &author, json!({"park": second.record_id, "name": "Second Ride", "category": "flat", "relocated_from": first_ride}),
    ).await?.record_id;
    let third_ride = create_ride(
        &app,
        &author,
        json!({"park": third.record_id, "name": "Third Ride", "category": "flat"}),
    )
    .await?
    .record_id;
    let first_details = format!("/rides/{first_ride}/details");
    let response = app
        .post(&first_details)
        .acting_as(&author)
        .json(json!({"version": "0", "relocated_from": second_ride}))
        .await;
    assert_field_error(
        response.session("errors"),
        Some(response.json()),
        "relocated_from",
    );

    app.post(&first_details)
        .acting_as(&newcomer)
        .json(json!({"version": "0", "relocated_from": third_ride}))
        .await
        .assert_status(302);
    let proposal = latest_revision(RecordType::Ride, &newcomer).await?;
    app.post(format!("/rides/{third_ride}/details"))
        .acting_as(&author)
        .json(json!({"version": "0", "relocated_from": second_ride}))
        .await
        .assert_status(302);
    app.get(format!("/api/v1/rides/{third_ride}"))
        .await
        .assert_json_path("relocated_from.id", json!(second_ride));

    let response = app
        .post(&first_details)
        .acting_as(&author)
        .json(json!({"version": "0", "relocated_from": third_ride}))
        .await;
    assert_field_error(
        response.session("errors"),
        Some(response.json()),
        "relocated_from",
    );
    let response = app
        .post(format!("/revisions/{}/accept", proposal.id))
        .acting_as(&reviewer)
        .form([("unused", "")])
        .await;
    assert_field_error(response.session("errors"), None, "relocated_from");
    app.get(format!("/api/v1/rides/{first_ride}"))
        .await
        .assert_json_path("relocated_from", Value::Null);
    Ok(())
}

#[laravel::test]
async fn ride_refuses_relocations_within_the_same_park(app: Application) -> laravel::Result<()> {
    let author = contributor("same_park_relocation_author", Role::Contributor, true).await?;
    let (park, _) = create_park(&app, &author, "Same Park", &[]).await?;
    let park = park.record_id;
    let source = create_ride(
        &app,
        &author,
        json!({"park": park, "name": "Original Ride", "category": "flat"}),
    )
    .await?
    .record_id;
    let destination = create_ride(
        &app,
        &author,
        json!({"park": park, "name": "Another Ride", "category": "flat"}),
    )
    .await?
    .record_id;

    let creation = app.post("/rides").acting_as(&author)
        .json(json!({"park": park, "name": "Invalid Ride", "category": "flat", "relocated_from": source}))
        .await;
    assert_field_error(
        creation.session("errors"),
        Some(creation.json()),
        "relocated_from",
    );
    let edit = app
        .post(format!("/rides/{destination}/details"))
        .acting_as(&author)
        .json(json!({"version": "0", "relocated_from": source}))
        .await;
    assert_field_error(edit.session("errors"), Some(edit.json()), "relocated_from");
    app.get(format!("/api/v1/rides/{source}"))
        .await
        .assert_json_path("relocated_to", Value::Null);
    Ok(())
}

#[laravel::test]
async fn coaster_ride_stats_are_optional_and_reviewed_independently(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("coaster_editor", Role::Contributor, true).await?;
    let newcomer = contributor("coaster_newcomer", Role::Contributor, false).await?;
    let reviewer = contributor("coaster_reviewer", Role::Moderator, true).await?;
    let (park, _) = create_park(&app, &author, "Coaster Park", &[]).await?;
    let park = park.record_id;
    let coaster = create_ride(
        &app,
        &author,
        json!({"park": park, "name": "Coaster", "category": "coaster"}),
    )
    .await?
    .record_id;
    let flat = create_ride(
        &app,
        &author,
        json!({"park": park, "name": "Flat", "category": "flat"}),
    )
    .await?
    .record_id;
    let api = format!("/api/v1/rides/{coaster}");
    let empty = json!({"height_m": null, "drop_m": null, "length_m": null, "top_speed_kmh": null, "inversions": null, "launched": null});
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("coaster", empty);
    let body: Value = serde_json::from_str(&app.get(format!("/api/v1/rides/{flat}")).await.text())?;
    assert!(body.get("coaster").is_none());
    let error = laravel::db::query!("INSERT INTO ride_coasters (ride_id) VALUES ({flat})")
        .statement()
        .await
        .expect_err("a Flat Ride cannot have a coaster row");
    assert!(
        error.to_string().contains("foreign key constraint"),
        "{error}"
    );

    app.post(format!("/rides/{flat}/details"))
        .acting_as(&author)
        .json(json!({"version": "0", "coaster": {"launched": false}}))
        .await
        .assert_status(422);
    let details = format!("/rides/{coaster}/details");
    app.post(&details)
        .acting_as(&author)
        .json(json!({"version": "0", "coaster": {"height_m": 0, "inversions": -1}}))
        .await
        .assert_status(422);
    app.post(&details).acting_as(&newcomer)
        .json(json!({"version": "0", "coaster": {"height_m": 61.3, "drop_m": 60, "length_m": 1200, "top_speed_kmh": 100, "inversions": 0, "launched": false}}))
        .await.assert_status(302);
    let proposed = latest_revision(RecordType::Ride, &newcomer).await?;
    assert_eq!(proposed.state, RevisionState::Pending);
    app.post(&details)
        .acting_as(&author)
        .json(json!({"version": "0", "coaster": {"height_m": 62}}))
        .await
        .assert_status(302);

    app.post(format!("/revisions/{}/accept", proposed.id))
        .acting_as(&reviewer)
        .await
        .assert_redirect_to("/review");
    assert_eq!(
        Revision::find_or_fail(proposed.id)
            .await?
            .superseded_fields
            .0,
        ["height_m"]
    );
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("coaster.height_m", 62.0)
        .assert_json_path("coaster.drop_m", 60.0)
        .assert_json_path("coaster.length_m", 1200.0)
        .assert_json_path("coaster.top_speed_kmh", 100.0)
        .assert_json_path("coaster.inversions", 0)
        .assert_json_path("coaster.launched", false);

    app.post(format!("/revisions/{}/reject", proposed.id))
        .acting_as(&reviewer)
        .await
        .assert_redirect_to("/review?tab=recent");
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("coaster.height_m", 62.0)
        .assert_json_path("coaster.inversions", Value::Null)
        .assert_json_path("coaster.launched", Value::Null);
    Ok(())
}

#[laravel::test]
async fn ride_manufacturer_is_optional_filterable_and_can_be_reviewed(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("manufacturer_ride_author", Role::Contributor, true).await?;
    let pending_author = contributor("manufacturer_ride_pending", Role::Contributor, false).await?;
    let reviewer = contributor("manufacturer_ride_reviewer", Role::Moderator, true).await?;
    let (park, _) = create_park(&app, &author, "Test Park", &[]).await?;
    let first = create_manufacturer(&app, &author, "First Foundry")
        .await?
        .record_id;
    let second = create_manufacturer(&app, &author, "Second Foundry")
        .await?
        .record_id;
    let ride = create_ride(
        &app,
        &author,
        json!({ "park": park.record_id, "name": "Coaster", "category": "coaster", "manufacturer": first }),
    )
    .await?;
    let unlinked = create_ride(
        &app,
        &author,
        json!({ "park": park.record_id, "name": "Flume", "category": "water" }),
    )
    .await?;
    let id = ride.record_id;
    assert_eq!(
        ride.changes.0["manufacturer"],
        json!({
            "from": null, "to": { "id": first, "name": "First Foundry" }
        })
    );
    app.get(format!("/api/v1/rides/{}", unlinked.record_id))
        .await
        .assert_ok()
        .assert_json_path("manufacturer", Value::Null);
    app.get(format!(
        "/api/v1/rides?manufacturer={first}&park={}&category=coaster",
        park.record_id
    ))
    .await
    .assert_ok()
    .assert_json_count_at("rides", 1)
    .assert_json_path("rides.0.id", id.to_string())
    .assert_json_path(
        "rides.0.manufacturer",
        json!({ "id": first, "name": "First Foundry" }),
    );
    app.get(format!("/api/v1/rides?manufacturer={second}"))
        .await
        .assert_ok()
        .assert_json_count_at("rides", 0);
    app.get("/api/v1/rides?manufacturer=invalid")
        .await
        .assert_status(400);
    app.get(format!("/manufacturers/{first}"))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("rides", json!([{ "id": id, "name": "Coaster" }]));

    let details = format!("/rides/{id}/details");
    app.post(&details)
        .acting_as(&pending_author)
        .json(json!({ "version": "0", "manufacturer": second }))
        .await
        .assert_status(302);
    let pending = latest_revision(RecordType::Ride, &pending_author).await?;
    assert_eq!(pending.state, RevisionState::Pending);
    assert_eq!(Ride::find_or_fail(id).await?.manufacturer_id, Some(first));
    app.post(format!("/revisions/{}/accept", pending.id))
        .acting_as(&reviewer)
        .await
        .assert_redirect_to("/review");
    assert_eq!(Ride::find_or_fail(id).await?.manufacturer_id, Some(second));
    app.post(format!("/revisions/{}/reject", pending.id))
        .acting_as(&reviewer)
        .await
        .assert_redirect_to("/review?tab=recent");
    assert_eq!(Ride::find_or_fail(id).await?.manufacturer_id, Some(first));

    app.post(&details)
        .acting_as(&author)
        .json(json!({ "version": "2", "manufacturer": null }))
        .await
        .assert_status(302);
    assert_eq!(Ride::find_or_fail(id).await?.manufacturer_id, None);
    app.get(format!("/manufacturers/{first}"))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("rides", json!([]));
    Ok(())
}

#[laravel::test]
async fn ride_refuses_unknown_pending_and_removed_manufacturers(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("invalid_manufacturer_ride", Role::Contributor, true).await?;
    let pending_author = contributor("pending_manufacturer_ride", Role::Contributor, false).await?;
    let reviewer = contributor("invalid_manufacturer_reviewer", Role::Moderator, true).await?;
    let (park, _) = create_park(&app, &author, "Test Park", &[]).await?;
    let pending = create_manufacturer(&app, &pending_author, "Pending Foundry").await?;
    let removed = create_manufacturer(&app, &author, "Removed Foundry").await?;
    let ride = create_ride(
        &app,
        &author,
        json!({ "park": park.record_id, "name": "Coaster", "category": "coaster" }),
    )
    .await?;
    let details = format!("/rides/{}/details", ride.record_id);
    app.post(&details)
        .acting_as(&pending_author)
        .json(json!({ "version": "0", "manufacturer": removed.record_id }))
        .await
        .assert_status(302);
    let pending_edit = latest_revision(RecordType::Ride, &pending_author).await?;
    app.post(format!("/revisions/{}/reject", removed.id))
        .acting_as(&reviewer)
        .await
        .assert_redirect_to("/review?tab=recent");

    for manufacturer in [uuid7(), pending.record_id, removed.record_id] {
        for (url, payload) in [
            (
                "/rides",
                json!({ "park": park.record_id, "name": "Invalid Ride", "category": "coaster", "manufacturer": manufacturer }),
            ),
            (
                details.as_str(),
                json!({ "version": "0", "manufacturer": manufacturer }),
            ),
        ] {
            let response = app.post(url).acting_as(&author).json(payload).await;
            assert_field_error(
                response.session("errors"),
                Some(response.json()),
                "manufacturer",
            );
        }
    }
    let response = app
        .post(format!("/revisions/{}/accept", pending_edit.id))
        .acting_as(&reviewer)
        .form([("unused", "")])
        .await;
    assert_field_error(response.session("errors"), None, "manufacturer");
    assert_eq!(
        Revision::find_or_fail(pending_edit.id).await?.state,
        RevisionState::Pending
    );
    assert_eq!(
        Ride::find_or_fail(ride.record_id).await?.manufacturer_id,
        None
    );
    assert_eq!(Ride::query().count().await?, 1);
    Ok(())
}

#[laravel::test]
async fn ride_model_sets_manufacturer_is_filterable_and_does_not_supply_server_side_stats(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("catalogue_author", Role::Contributor, true).await?;
    let (park, _) = create_park(&app, &author, "Test Park", &[]).await?;
    let maker = create_manufacturer(&app, &author, "First Foundry").await?;
    let other = create_manufacturer(&app, &author, "Another Foundry").await?;
    app.post("/ride-models")
        .acting_as(&author)
        .json(json!({
            "name": "Compact Coaster",
            "manufacturer": maker.record_id,
            "category": "coaster",
            "min_height_cm": 100,
            "max_height_cm": 190,
        }))
        .await
        .assert_status(302);
    let model = latest_revision(RecordType::RideModel, &author).await?;
    let invalid = app
        .post("/rides")
        .acting_as(&author)
        .json(json!({
            "park": park.record_id, "name": "Wrong Foundry", "category": "coaster",
            "manufacturer": other.record_id, "ride_model": model.record_id,
        }))
        .await;
    assert_field_error(
        invalid.session("errors"),
        Some(invalid.json()),
        "ride_model",
    );
    let unlinked = create_ride(
        &app,
        &author,
        json!({
            "park": park.record_id, "name": "Other Ride", "category": "coaster",
        }),
    )
    .await?;
    let linked = create_ride(
        &app,
        &author,
        json!({
            "park": park.record_id, "name": "Actual Installation", "category": "coaster",
            "ride_model": model.record_id, "min_height_cm": 115,
        }),
    )
    .await?;
    let id = linked.record_id;
    let ride = Ride::find_or_fail(id).await?;
    assert_eq!(ride.manufacturer_id, Some(maker.record_id));
    assert_eq!(ride.ride_model_id, Some(model.record_id));
    assert_eq!(ride.min_height_cm, Some(115));
    assert_eq!(ride.max_height_cm, None);
    assert_eq!(
        linked.changes.0["manufacturer"]["to"]["id"],
        maker.record_id.to_string()
    );
    assert_eq!(
        linked.changes.0["ride_model"]["to"]["id"],
        model.record_id.to_string()
    );

    app.get(format!("/api/v1/rides?ride_model={}", model.record_id))
        .await
        .assert_ok()
        .assert_json_count_at("rides", 1)
        .assert_json_path("rides.0.id", id.to_string())
        .assert_json_path("rides.0.ride_model.name", "Compact Coaster");
    app.get("/api/v1/rides?ride_model=bogus")
        .await
        .assert_status(400);

    let response = app
        .post(format!("/rides/{id}/details"))
        .acting_as(&author)
        .json(json!({ "version": "0", "manufacturer": other.record_id }))
        .await;
    assert_field_error(
        response.session("errors"),
        Some(response.json()),
        "ride_model",
    );
    app.post(format!("/ride-models/{}/details", model.record_id))
        .acting_as(&author)
        .json(json!({ "version": "0", "category": "coaster", "min_height_cm": 140, "max_height_cm": 195 }))
        .await
        .assert_status(302);
    let ride = Ride::find_or_fail(id).await?;
    assert_eq!(
        (ride.min_height_cm, ride.max_height_cm, ride.version),
        (Some(115), None, 0)
    );
    let ride = Ride::find_or_fail(unlinked.record_id).await?;
    assert_eq!(
        (ride.min_height_cm, ride.max_height_cm, ride.version),
        (None, None, 0)
    );
    Ok(())
}

#[laravel::test]
async fn rejecting_a_manufacturer_creation_with_rides_is_refused(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("manufacturer_guard_author", Role::Contributor, true).await?;
    let reviewer = contributor("manufacturer_guard_reviewer", Role::Moderator, true).await?;
    let (park, _) = create_park(&app, &author, "Test Park", &[]).await?;
    let manufacturer = create_manufacturer(&app, &author, "Guarded Foundry").await?;
    let id = manufacturer.record_id;
    let mut rides = Vec::new();
    for name in ["Alpha Coaster", "Beta Coaster"] {
        rides.push(create_ride(
            &app,
            &author,
            json!({ "park": park.record_id, "name": name, "category": "coaster", "manufacturer": id }),
        )
        .await?.record_id);
    }
    let response = app
        .post(format!("/revisions/{}/reject", manufacturer.id))
        .acting_as(&reviewer)
        .form([("reason", "should not be removed")])
        .await;
    let message = assert_field_error(response.session("errors"), None, "revision");
    assert!(
        message.contains("Alpha Coaster") && message.contains("Beta Coaster"),
        "{message}"
    );
    assert!(Manufacturer::find(id).await?.is_some());
    assert_eq!(
        Revision::find_or_fail(manufacturer.id).await?.state,
        RevisionState::Accepted
    );
    for ride in rides {
        assert_eq!(Ride::find_or_fail(ride).await?.manufacturer_id, Some(id));
    }
    let error = Manufacturer::query()
        .filter(Manufacturer::id.eq(id))
        .delete()
        .await
        .expect_err("database must refuse to delete a Manufacturer that Rides name");
    assert!(
        error.to_string().contains("rides_manufacturer_id_foreign"),
        "{error}"
    );
    Ok(())
}

#[laravel::test]
async fn trusted_contributor_creates_and_edits_ride_live(app: Application) -> laravel::Result<()> {
    let author = contributor("trusted_ride", Role::Contributor, true).await?;
    let (park_rev, areas) = create_park(
        &app,
        &author,
        "Alton Towers",
        &["Forbidden Valley", "X-Sector"],
    )
    .await?;
    let park_id = park_rev.record_id;
    let forbidden_valley = areas
        .iter()
        .find(|area| area.name == "Forbidden Valley")
        .unwrap();
    let x_sector = areas.iter().find(|area| area.name == "X-Sector").unwrap();

    // Create a Ride with Area, Category, heights and Status.
    let creation = create_ride(
        &app,
        &author,
        json!({
            "park": park_id.to_string(),
            "area": forbidden_valley.id.to_string(),
            "name": "Nemesis",
            "category": "coaster",
            "min_height_cm": 140,
            "max_height_cm": 195,
            "status": "operating",
            "began": "1994-03-19",
        }),
    )
    .await?;
    assert_eq!(creation.state, RevisionState::Accepted);
    let ride_id = creation.record_id;

    // Public API returns the Ride with all fields.
    let api = app.get(format!("/api/v1/rides/{ride_id}")).await.json();
    assert_eq!(api["id"], ride_id.to_string());
    assert_eq!(api["name"], "Nemesis");
    assert_eq!(api["park"]["id"], park_id.to_string());
    assert_eq!(api["park"]["name"], "Alton Towers");
    assert_eq!(api["area"]["id"], forbidden_valley.id.to_string());
    assert_eq!(api["area"]["name"], "Forbidden Valley");
    assert_eq!(api["category"], "coaster");
    assert_eq!(api["min_height_cm"], 140);
    assert_eq!(api["max_height_cm"], 195);
    assert_eq!(api["status_history"][0]["status"], "operating");
    assert_eq!(api["status_history"][0]["began"], "1994-03-19");
    assert_eq!(api["name_history"][0]["name"], "Nemesis");

    // Rename the Ride.
    app.post(format!("/rides/{ride_id}/name"))
        .acting_as(&author)
        .form([
            ("name", "Nemesis Reborn"),
            ("operation", "rename"),
            ("first_used", "2024-03-16"),
            ("version", "0"),
        ])
        .await
        .assert_redirect_to(format!("/rides/{ride_id}"));

    // Update details (move to another Area of the same Park and change heights).
    app.post(format!("/rides/{ride_id}/details"))
        .acting_as(&author)
        .json(json!({
            "area": x_sector.id.to_string(),
            "min_height_cm": 135,
            "max_height_cm": null,
            "version": "1",
        }))
        .await
        .assert_redirect_to(format!("/rides/{ride_id}"));

    // Add a Status entry.
    app.post(format!("/rides/{ride_id}/status"))
        .acting_as(&author)
        .json(json!({
            "status": "refurbishing",
            "began": "2025-11",
            "operation": "add",
            "version": "2",
        }))
        .await
        .assert_redirect_to(format!("/rides/{ride_id}"));

    let updated = app.get(format!("/api/v1/rides/{ride_id}")).await.json();
    assert_eq!(updated["name"], "Nemesis Reborn");
    assert_eq!(updated["name_history"].as_array().unwrap().len(), 2);
    assert_eq!(updated["area"]["id"], x_sector.id.to_string());
    assert_eq!(updated["min_height_cm"], 135);
    assert!(updated["max_height_cm"].is_null());
    assert_eq!(updated["status_history"].as_array().unwrap().len(), 2);
    assert_eq!(updated["status_history"][1]["status"], "refurbishing");

    // Revisions API lists all 4 Revisions.
    let revisions = app
        .get(format!("/api/v1/rides/{ride_id}/revisions"))
        .await
        .json();
    assert_eq!(revisions["revisions"].as_array().unwrap().len(), 4);

    // Park sheet Inertia props include the Ride with its Area.
    let park_page = app.get(format!("/parks/{park_id}")).await;
    park_page
        .assert_ok()
        .assert_inertia()
        .has_count("rides", 1)
        .equals("rides.0.name", "Nemesis Reborn")
        .equals("rides.0.area_id", x_sector.id.to_string());

    Ok(())
}

#[laravel::test]
async fn contributor_in_review_creates_pending_ride_and_reviewer_accepts(
    app: Application,
) -> laravel::Result<()> {
    let trusted = contributor("park_owner", Role::Contributor, true).await?;
    let newcomer = contributor("ride_newcomer", Role::Contributor, false).await?;
    let reviewer = contributor("ride_reviewer", Role::Moderator, true).await?;
    let (park_rev, _) = create_park(&app, &trusted, "Thorpe Park", &[]).await?;
    let park_id = park_rev.record_id;

    let response = app
        .post("/rides")
        .acting_as(&newcomer)
        .json(json!({
            "park": park_id.to_string(),
            "name": "Hyperia",
            "category": "coaster",
            "min_height_cm": 130,
        }))
        .await;
    response.assert_redirect_to("/settings?created=ride#your-revisions");

    let pending = latest_revision(RecordType::Ride, &newcomer).await?;
    assert_eq!(pending.state, RevisionState::Pending);
    assert!(Ride::find(pending.record_id).await?.is_none());
    app.get(format!("/api/v1/rides/{}", pending.record_id))
        .await
        .assert_status(404);

    // Reviewer Accepts the Pending Ride.
    app.post(format!("/revisions/{}/accept", pending.id))
        .acting_as(&reviewer)
        .await
        .assert_redirect_to("/review");

    let ride = Ride::find(pending.record_id)
        .await?
        .expect("Ride is live after Accept");
    assert_eq!(ride.name, "Hyperia");
    assert_eq!(ride.min_height_cm, Some(130));
    app.get(format!("/api/v1/rides/{}", ride.id))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn changing_park_or_category_and_invalid_park_or_area_are_refused(
    app: Application,
) -> laravel::Result<()> {
    let trusted = contributor("validator_user", Role::Contributor, true).await?;
    let newcomer = contributor("pending_park_author", Role::Contributor, false).await?;
    let reviewer = contributor("validator_reviewer", Role::Moderator, true).await?;

    let (park_a, areas_a) = create_park(&app, &trusted, "Park A", &["Area A"]).await?;
    let (park_b, areas_b) = create_park(&app, &trusted, "Park B", &["Area B"]).await?;
    let (pending_park, _) = create_park(&app, &newcomer, "Pending Park", &[]).await?;
    let (removed_park, _) = create_park(&app, &trusted, "Removed Park", &[]).await?;
    app.post(format!("/revisions/{}/reject", removed_park.id))
        .acting_as(&reviewer)
        .form([("reason", "duplicate")])
        .await
        .assert_redirect_to("/review?tab=recent");

    // Area from another Park is refused on create.
    let wrong_area = app
        .post("/rides")
        .acting_as(&trusted)
        .json(json!({
            "park": park_a.record_id.to_string(),
            "area": areas_b[0].id.to_string(),
            "name": "Wrong Area Ride",
            "category": "flat",
        }))
        .await;
    assert_field_error(
        wrong_area.session("errors"),
        Some(wrong_area.json()),
        "area",
    );

    // Unknown Park, Pending Park and Removed Park are refused on create.
    for bad_park in [uuid7(), pending_park.record_id, removed_park.record_id] {
        let resp = app
            .post("/rides")
            .acting_as(&trusted)
            .json(json!({
                "park": bad_park.to_string(),
                "name": "Bad Park Ride",
                "category": "dark",
            }))
            .await;
        assert_field_error(resp.session("errors"), Some(resp.json()), "park");
    }

    // Inverted height range is refused.
    let bad_height = app
        .post("/rides")
        .acting_as(&trusted)
        .json(json!({
            "park": park_a.record_id.to_string(),
            "name": "Inverted Heights",
            "category": "water",
            "min_height_cm": 150,
            "max_height_cm": 120,
        }))
        .await;
    assert_field_error(
        bad_height.session("errors"),
        Some(bad_height.json()),
        "max_height_cm",
    );

    // Create a valid Ride.
    let ride_rev = create_ride(
        &app,
        &trusted,
        json!({
            "park": park_a.record_id.to_string(),
            "area": areas_a[0].id.to_string(),
            "name": "Immutable Ride",
            "category": "coaster",
        }),
    )
    .await?;
    let ride_id = ride_rev.record_id;

    // Changing Park is refused with a validation error on `park`.
    let move_park = app
        .post(format!("/rides/{ride_id}/details"))
        .acting_as(&trusted)
        .json(json!({
            "park": park_b.record_id.to_string(),
            "version": "0",
        }))
        .await;
    assert_field_error(move_park.session("errors"), Some(move_park.json()), "park");

    // Changing Category is refused with a validation error on `category`.
    let change_cat = app
        .post(format!("/rides/{ride_id}/details"))
        .acting_as(&trusted)
        .json(json!({
            "category": "flat",
            "version": "0",
        }))
        .await;
    assert_field_error(
        change_cat.session("errors"),
        Some(change_cat.json()),
        "category",
    );

    // Setting an Area from another Park on edit is refused on `area`.
    let wrong_edit_area = app
        .post(format!("/rides/{ride_id}/details"))
        .acting_as(&trusted)
        .json(json!({
            "area": areas_b[0].id.to_string(),
            "version": "0",
        }))
        .await;
    assert_field_error(
        wrong_edit_area.session("errors"),
        Some(wrong_edit_area.json()),
        "area",
    );

    Ok(())
}

#[laravel::test]
async fn rejecting_park_with_rides_is_refused_with_ride_names_and_leaves_data_intact(
    app: Application,
) -> laravel::Result<()> {
    let trusted = contributor("park_guard_author", Role::Contributor, true).await?;
    let reviewer = contributor("park_guard_reviewer", Role::Moderator, true).await?;
    let (park_rev, _) = create_park(&app, &trusted, "Guard Park", &[]).await?;
    let park_id = park_rev.record_id;

    let ride_a = create_ride(
        &app,
        &trusted,
        json!({ "park": park_id.to_string(), "name": "Alpha Coaster", "category": "coaster" }),
    )
    .await?;
    let ride_b = create_ride(
        &app,
        &trusted,
        json!({ "park": park_id.to_string(), "name": "Beta Flume", "category": "water" }),
    )
    .await?;

    // Rejecting the Park's accepted creation fails and names the Rides.
    let response = app
        .post(format!("/revisions/{}/reject", park_rev.id))
        .acting_as(&reviewer)
        .form([("reason", "not a real park")])
        .await;
    let message = assert_field_error(response.session("errors"), None, "revision");
    assert!(
        message.contains("Alpha Coaster") && message.contains("Beta Flume"),
        "expected Ride names in refusal message, got: {message}"
    );

    // Park and Rides are completely untouched.
    assert!(Park::find(park_id).await?.is_some());
    assert!(Ride::find(ride_a.record_id).await?.is_some());
    assert!(Ride::find(ride_b.record_id).await?.is_some());
    assert_eq!(
        Revision::find(park_rev.id).await?.unwrap().state,
        RevisionState::Accepted
    );

    // Removing both Rides first returns 410 for them, then allows removing the Park.
    for ride in [&ride_a, &ride_b] {
        app.post(format!("/revisions/{}/reject", ride.id))
            .acting_as(&reviewer)
            .form([("reason", "removed")])
            .await
            .assert_redirect_to("/review?tab=recent");
        app.get(format!("/api/v1/rides/{}", ride.record_id))
            .await
            .assert_status(410);
        app.get(format!("/rides/{}", ride.record_id))
            .await
            .assert_status(410);
    }

    app.post(format!("/revisions/{}/reject", park_rev.id))
        .acting_as(&reviewer)
        .form([("reason", "now empty")])
        .await
        .assert_redirect_to("/review?tab=recent");
    assert!(Park::find(park_id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn admin_delete_ride_command_erases_revisions(app: Application) -> laravel::Result<()> {
    let trusted = contributor("delete_ride_author", Role::Contributor, true).await?;
    let _admin = contributor("delete_ride_admin", Role::Admin, true).await?;
    let (park_rev, _) = create_park(&app, &trusted, "Delete Test Park", &[]).await?;
    let ride_rev = create_ride(
        &app,
        &trusted,
        json!({
            "park": park_rev.record_id.to_string(),
            "name": "Secret Ride",
            "category": "dark",
        }),
    )
    .await?;

    let command = format!(
        "delete-ride {} --as delete_ride_admin --reason copyright",
        ride_rev.record_id
    );
    app.command(&command).await.assert_successful();

    assert!(Ride::find(ride_rev.record_id).await?.is_none());
    let erased = Revision::find(ride_rev.id).await?.unwrap();
    assert!(erased.erased_at.is_some());
    assert!(erased.changes.0.is_empty());
    app.get(format!("/api/v1/rides/{}", ride_rev.record_id))
        .await
        .assert_status(410);

    Ok(())
}

#[laravel::test]
async fn rides_api_supports_cursor_paging_and_park_and_category_filters(
    app: Application,
) -> laravel::Result<()> {
    let trusted = contributor("api_ride_author", Role::Contributor, true).await?;
    let (park_1, _) = create_park(&app, &trusted, "API Park One", &[]).await?;
    let (park_2, _) = create_park(&app, &trusted, "API Park Two", &[]).await?;

    let r1 = create_ride(
        &app,
        &trusted,
        json!({ "park": park_1.record_id.to_string(), "name": "Coaster 1", "category": "coaster" }),
    )
    .await?;
    let r2 = create_ride(
        &app,
        &trusted,
        json!({ "park": park_1.record_id.to_string(), "name": "Flume 1", "category": "water" }),
    )
    .await?;
    let r3 = create_ride(
        &app,
        &trusted,
        json!({ "park": park_2.record_id.to_string(), "name": "Train 1", "category": "transport" }),
    )
    .await?;

    // Cursor paging with limit=2.
    let page1 = app.get("/api/v1/rides?limit=2").await.json();
    assert_eq!(page1["rides"].as_array().unwrap().len(), 2);
    let next = page1["next"].as_str().expect("next cursor");
    let page2 = app
        .get(format!("/api/v1/rides?limit=2&after={next}"))
        .await
        .json();
    assert_eq!(page2["rides"].as_array().unwrap().len(), 1);
    assert!(page2["next"].is_null());

    // Filter by park.
    let by_park = app
        .get(format!("/api/v1/rides?park={}", park_1.record_id))
        .await
        .json();
    let park_ids: Vec<&str> = by_park["rides"]
        .as_array()
        .unwrap()
        .iter()
        .map(|ride| ride["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        park_ids,
        vec![r1.record_id.to_string(), r2.record_id.to_string()]
    );

    // Filter by category.
    let by_category = app.get("/api/v1/rides?category=transport").await.json();
    assert_eq!(by_category["rides"].as_array().unwrap().len(), 1);
    assert_eq!(by_category["rides"][0]["id"], r3.record_id.to_string());

    // Invalid filters and IDs return 400; unknown Ride returns 404.
    app.get("/api/v1/rides?park=not-a-uuid")
        .await
        .assert_status(400);
    app.get("/api/v1/rides?category=spaceship")
        .await
        .assert_status(400);
    app.get("/api/v1/rides/not-a-uuid").await.assert_status(400);
    app.get(format!("/api/v1/rides/{}", uuid7()))
        .await
        .assert_status(404);

    Ok(())
}
