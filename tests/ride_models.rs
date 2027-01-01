use app::models::{
    CURRENT_TERMS_VERSION, RecordType, Revision, RevisionState, Ride, RideModel, RideModelCoaster,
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

async fn latest(record_type: RecordType) -> laravel::Result<Revision> {
    Ok(Revision::query()
        .filter(Revision::record_type.eq(record_type))
        .order_by(Revision::id.desc())
        .first()
        .await?
        .expect("a Revision"))
}

async fn manufacturer(app: &Application, author: &User, name: &str) -> laravel::Result<Revision> {
    app.post("/manufacturers")
        .acting_as(author)
        .json(json!({"name": name}))
        .await
        .assert_status(302);
    latest(RecordType::Manufacturer).await
}

#[laravel::test]
async fn coaster_ride_model_stats_clear_on_category_change_and_return_on_rejection(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("model_editor", Role::Contributor, true).await?;
    let reviewer = contributor("model_reviewer", Role::Moderator, true).await?;
    let maker = manufacturer(&app, &author, "Foundry").await?.record_id;
    app.post("/ride-models").acting_as(&author)
        .json(json!({"name": "Invalid", "manufacturer": maker, "category": "flat", "coaster": {"height_m": 40}}))
        .await.assert_status(422);
    app.post("/ride-models")
        .acting_as(&author)
        .json(json!({"name": "Undefined Category", "manufacturer": maker}))
        .await
        .assert_status(302);
    let uncategorised = latest(RecordType::RideModel).await?.record_id;
    let error = laravel::db::query!(
        "INSERT INTO ride_model_coasters (ride_model_id) VALUES ({uncategorised})"
    )
    .statement()
    .await
    .expect_err("a Ride Model without a Category cannot have a coaster row");
    assert!(
        error.to_string().contains("foreign key constraint"),
        "{error}"
    );

    app.post("/ride-models").acting_as(&author)
        .json(json!({"name": "Coaster Model", "manufacturer": maker, "category": "coaster", "coaster": {"height_m": 61.3, "launched": false}}))
        .await.assert_status(302);
    let id = latest(RecordType::RideModel).await?.record_id;
    let api = format!("/api/v1/ride-models/{id}");
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("coaster.height_m", 61.3)
        .assert_json_path("coaster.launched", false);

    app.post(format!("/ride-models/{id}/details"))
        .acting_as(&author)
        .json(json!({"version": "0", "category": "flat"}))
        .await
        .assert_status(302);
    let edit = latest(RecordType::RideModel).await?;
    assert_eq!(
        edit.changes.0["height_m"],
        json!({"from": 61.3, "to": null})
    );
    assert_eq!(
        edit.changes.0["launched"],
        json!({"from": false, "to": null})
    );
    assert!(RideModelCoaster::find(id).await?.is_none());
    let body: Value = serde_json::from_str(&app.get(&api).await.text())?;
    assert_eq!(body["category"], "flat");
    assert!(body.get("coaster").is_none());

    app.post(format!("/revisions/{}/reject", edit.id))
        .acting_as(&reviewer)
        .await
        .assert_status(302);
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("category", "coaster")
        .assert_json_path("coaster.height_m", 61.3)
        .assert_json_path("coaster.launched", false);
    Ok(())
}

#[laravel::test]
async fn blocked_ride_model_reclassification_preserves_all_coaster_stats(
    app: Application,
) -> laravel::Result<()> {
    let pending = contributor("pending_reclassification", Role::Contributor, false).await?;
    let reviewer = contributor("reclassification_reviewer", Role::Moderator, true).await?;
    let maker = manufacturer(&app, &reviewer, "Foundry").await?.record_id;
    app.post("/ride-models")
        .acting_as(&reviewer)
        .json(json!({"name": "Coaster Model", "manufacturer": maker, "category": "coaster", "coaster": {"height_m": 61.3, "launched": false}}))
        .await
        .assert_status(302);
    let id = latest(RecordType::RideModel).await?.record_id;
    let details = format!("/ride-models/{id}/details");
    app.post(&details)
        .acting_as(&pending)
        .json(json!({"version": "0", "category": "flat"}))
        .await
        .assert_status(302);
    let reclassification = latest(RecordType::RideModel).await?;
    app.post(&details)
        .acting_as(&reviewer)
        .json(json!({"version": "0", "category": "coaster", "coaster": {"height_m": 70.5, "launched": false}}))
        .await
        .assert_status(302);

    app.post(format!("/revisions/{}/accept", reclassification.id))
        .acting_as(&reviewer)
        .await
        .assert_status(302);

    app.get(format!("/api/v1/ride-models/{id}"))
        .await
        .assert_ok()
        .assert_json_path("category", "coaster")
        .assert_json_path("coaster.height_m", 70.5)
        .assert_json_path("coaster.launched", false);
    let revision = Revision::find_or_fail(reclassification.id).await?;
    assert_eq!(
        revision.superseded_fields.0,
        ["category", "height_m", "launched"]
    );
    Ok(())
}

#[laravel::test]
async fn published_ride_models_have_editable_stats_and_name_history_and_can_be_filtered(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("editor", Role::Contributor, true).await?;
    let maker = manufacturer(&app, &author, "Foundry").await?;
    let other = manufacturer(&app, &author, "Other Foundry").await?;
    let page = app
        .get("/ride-models/new")
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia();
    assert_eq!(page.page().component, "RideModels/New");
    page.equals("manufacturers.0.name", "Foundry");
    app.get("/api/v1/ride-models?manufacturer=bogus")
        .await
        .assert_status(400);
    app.get("/api/v1/ride-models/unknown")
        .await
        .assert_status(400);
    for payload in [
        json!({"name": "Missing Maker"}),
        json!({"name": "Unknown Maker", "manufacturer": uuid7()}),
        json!({"name": "Inverted Range", "manufacturer": maker.record_id, "min_height_cm": 150, "max_height_cm": 120}),
    ] {
        app.post("/ride-models")
            .acting_as(&author)
            .json(payload)
            .await
            .assert_status(422);
    }
    app.get("/api/v1/ride-models")
        .await
        .assert_ok()
        .assert_json_count_at("ride_models", 0);
    app.post("/ride-models").acting_as(&author)
        .json(json!({"name": "Compact", "manufacturer": maker.record_id, "category": "coaster", "min_height_cm": 105}))
        .await.assert_status(302);
    let id = latest(RecordType::RideModel).await?.record_id;
    let url = format!("/ride-models/{id}");
    let api = format!("/api/v1{url}");
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("manufacturer.name", "Foundry")
        .assert_json_path("category", "coaster")
        .assert_json_path("min_height_cm", 105);
    app.get(format!(
        "/api/v1/ride-models?manufacturer={}",
        maker.record_id
    ))
    .await
    .assert_ok()
    .assert_json_count_at("ride_models", 1);
    app.get(format!(
        "/api/v1/ride-models?manufacturer={}",
        other.record_id
    ))
    .await
    .assert_ok()
    .assert_json_count_at("ride_models", 0);
    app.get(format!("/manufacturers/{}", maker.record_id))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("ride_models.0.name", "Compact");
    app.post(format!("{url}/name"))
        .acting_as(&author)
        .form([
            ("version", "0"),
            ("name", "Compact II"),
            ("operation", "rename"),
            ("first_used", "2025"),
        ])
        .await
        .assert_redirect_to(&url);
    app.post(format!("{url}/details")).acting_as(&author)
        .json(json!({"version": "1", "category": "coaster", "min_height_cm": 120, "max_height_cm": 180}))
        .await.assert_redirect_to(&url);
    let page = app.get(&url).await.assert_ok().assert_inertia();
    assert_eq!(page.page().component, "RideModels/Show");
    page.equals("ride_model.name", "Compact II")
        .equals("ride_model.min_height_cm", 120)
        .equals("ride_model.max_height_cm", 180)
        .equals("rides", json!([]));
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("name_history.0.name", "Compact")
        .assert_json_path("name_history.1.name", "Compact II");
    Ok(())
}

#[laravel::test]
async fn ride_model_revisions_are_reviewable_and_only_admins_can_delete(
    app: Application,
) -> laravel::Result<()> {
    let pending = contributor("new_editor", Role::Contributor, false).await?;
    let moderator = contributor("moderator", Role::Moderator, true).await?;
    let admin = contributor("admin", Role::Admin, true).await?;
    let maker = manufacturer(&app, &moderator, "Foundry").await?;
    app.post("/ride-models")
        .acting_as(&pending)
        .json(json!({"name": "Pending Model", "manufacturer": maker.record_id}))
        .await
        .assert_redirect_to("/settings?created=ride_model#your-revisions");
    let creation = latest(RecordType::RideModel).await?;
    let id = creation.record_id;
    let api = format!("/api/v1/ride-models/{id}");
    app.get(&api).await.assert_status(404);
    app.get("/review")
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.record_type", "ride_model")
        .equals("revisions.0.record_name", "Pending Model");
    app.post(format!("/revisions/{}/accept", creation.id))
        .acting_as(&moderator)
        .await
        .assert_status(302);
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("name", "Pending Model");

    app.post(format!("/ride-models/{id}/details"))
        .acting_as(&moderator)
        .json(json!({"version": "0", "category": "coaster", "min_height_cm": 125}))
        .await
        .assert_status(302);
    let edit = latest(RecordType::RideModel).await?;
    app.post(format!("/revisions/{}/reject", edit.id))
        .acting_as(&moderator)
        .await
        .assert_status(302);
    let current = RideModel::find_or_fail(id).await?;
    assert_eq!(current.min_height_cm, None);
    assert_eq!(current.category, None);
    app.post(format!("/revisions/{}/reject", creation.id))
        .acting_as(&moderator)
        .await
        .assert_status(302);
    app.get(&api)
        .await
        .assert_status(410)
        .assert_json_path("error", "This Ride Model was removed.");
    let page = app
        .get(format!("/ride-models/{id}"))
        .await
        .assert_status(410)
        .assert_inertia();
    assert_eq!(page.page().component, "RideModels/Removed");
    app.get(format!("{api}/revisions")).await.assert_ok();
    app.command(&format!(
        "delete-ride-model {id} --as {}",
        moderator.username.as_deref().unwrap()
    ))
    .await
    .assert_failed();
    app.command(&format!(
        "delete-ride-model {id} --as {} --reason Spam",
        admin.username.as_deref().unwrap()
    ))
    .await
    .assert_successful();
    let erased = Revision::find_or_fail(creation.id).await?;
    assert!(erased.erased_at.is_some());
    assert!(erased.changes.0.is_empty());
    Ok(())
}

#[laravel::test]
async fn removing_a_referenced_ride_model_or_manufacturer_names_the_blocking_records(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("editor", Role::Contributor, true).await?;
    let moderator = contributor("moderator", Role::Moderator, true).await?;
    let maker = manufacturer(&app, &author, "Foundry").await?;
    app.post("/ride-models")
        .acting_as(&author)
        .json(json!({"name": "Guarded Catalogue Model", "manufacturer": maker.record_id}))
        .await
        .assert_status(302);
    let model = latest(RecordType::RideModel).await?;
    app.post("/parks")
        .acting_as(&author)
        .json(json!({"name": "Park", "country": "GB-ENG"}))
        .await
        .assert_status(302);
    let park = latest(RecordType::Park).await?;
    for name in ["First Installation", "Second Installation"] {
        app.post("/rides").acting_as(&author)
            .json(json!({"park": park.record_id, "name": name, "category": "coaster", "ride_model": model.record_id}))
            .await.assert_status(302);
    }
    let id = model.record_id;
    app.get(format!("/ride-models/{id}"))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("rides.0.name", "First Installation")
        .equals("rides.1.name", "Second Installation");
    for (revision, names) in [
        (model, &["First Installation", "Second Installation"][..]),
        (maker, &["Guarded Catalogue Model"][..]),
    ] {
        let response = app
            .post(format!("/revisions/{}/reject", revision.id))
            .acting_as(&moderator)
            .form([("reason", "Duplicate")])
            .await;
        let errors = response
            .session("errors")
            .expect("revision validation error");
        for name in names {
            assert!(errors.to_string().contains(name), "{errors}");
        }
        assert_eq!(
            Revision::find_or_fail(revision.id).await?.state,
            RevisionState::Accepted
        );
    }
    Ok(())
}

#[laravel::test]
async fn rejecting_a_ride_edit_restores_the_manufacturer_without_the_removed_model(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("editor", Role::Contributor, true).await?;
    let moderator = contributor("moderator", Role::Moderator, true).await?;
    let original = manufacturer(&app, &author, "Original Foundry").await?;
    let replacement = manufacturer(&app, &author, "Replacement Foundry").await?;
    app.post("/ride-models")
        .acting_as(&author)
        .json(json!({ "name": "Compact Coaster", "manufacturer": original.record_id }))
        .await
        .assert_status(302);
    let model = latest(RecordType::RideModel).await?;
    app.post("/parks")
        .acting_as(&author)
        .json(json!({ "name": "Park", "country": "GB-ENG" }))
        .await
        .assert_status(302);
    let park = latest(RecordType::Park).await?;
    app.post("/rides")
        .acting_as(&author)
        .json(json!({
            "park": park.record_id, "name": "Coaster", "category": "coaster", "ride_model": model.record_id
        }))
        .await
        .assert_status(302);
    let ride = latest(RecordType::Ride).await?;
    let details = format!("/rides/{}/details", ride.record_id);
    app.post(&details)
        .acting_as(&author)
        .json(json!({ "version": "0", "manufacturer": replacement.record_id, "ride_model": null }))
        .await
        .assert_status(302);
    let edit = latest(RecordType::Ride).await?;
    assert_ne!(edit.id, ride.id);
    assert_eq!(edit.state, RevisionState::Accepted);
    for revision in [model.id, edit.id] {
        app.post(format!("/revisions/{revision}/reject"))
            .acting_as(&moderator)
            .await
            .assert_redirect_to("/review?tab=recent");
    }

    let rejected = Revision::find_or_fail(edit.id).await?;
    assert_eq!(rejected.state, RevisionState::Rejected);
    assert_eq!(rejected.kept_fields.0, ["ride_model"]);
    let current = Ride::find_or_fail(ride.record_id).await?;
    assert_eq!(current.manufacturer_id, Some(original.record_id));
    assert_eq!(current.ride_model_id, None);
    Ok(())
}
