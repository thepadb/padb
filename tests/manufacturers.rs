use app::models::{CURRENT_TERMS_VERSION, RecordType, Revision, RevisionState, Role, User};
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
        terms_version: CURRENT_TERMS_VERSION,
    })
    .await
}

async fn latest(author: &User) -> laravel::Result<Revision> {
    Ok(Revision::query()
        .filter(Revision::record_type.eq(RecordType::Manufacturer))
        .filter(Revision::contributor_id.eq(author.id))
        .order_by(Revision::id.desc())
        .first()
        .await?
        .expect("a Manufacturer Revision"))
}

async fn create_manufacturer(
    app: &Application,
    author: &User,
    name: &str,
) -> laravel::Result<Revision> {
    app.post("/manufacturers")
        .acting_as(author)
        .form([("name", name)])
        .await
        .assert_status(302);
    latest(author).await
}

async fn change_country(
    app: &Application,
    author: &User,
    id: Uuid,
    version: &str,
    country: &str,
) -> laravel::Result<Revision> {
    app.post(format!("/manufacturers/{id}/country"))
        .acting_as(author)
        .form([("version", version), ("country", country)])
        .await
        .assert_redirect_to(format!("/manufacturers/{id}"));
    latest(author).await
}

async fn rename(
    app: &Application,
    author: &User,
    id: Uuid,
    version: &str,
    name: &str,
) -> laravel::Result<Revision> {
    app.post(format!("/manufacturers/{id}/name"))
        .acting_as(author)
        .form([
            ("name", name),
            ("operation", "rename"),
            ("first_used", "2000-06"),
            ("version", version),
        ])
        .await
        .assert_redirect_to(format!("/manufacturers/{id}"));
    latest(author).await
}

#[laravel::test]
async fn live_forms_and_cursor_paged_public_api(app: Application) -> laravel::Result<()> {
    let author = contributor("Editor", Role::TrustedContributor, true).await?;
    app.get("/manufacturers/new")
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Manufacturers/New");
    app.get("/manufacturers")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Manufacturers/Index");
    app.get("/api/v1/manufacturers")
        .await
        .assert_ok()
        .assert_json_count_at("manufacturers", 0);
    let first = create_manufacturer(&app, &author, "First Manufacturer").await?;
    let second = create_manufacturer(&app, &author, "Second Manufacturer").await?;
    let id = first.record_id;
    rename(&app, &author, id, "0", "Renamed Manufacturer").await?;
    app.get(format!("/manufacturers/{id}"))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Manufacturers/Show")
        .equals("manufacturer.name", "Renamed Manufacturer")
        .equals("version", "1");
    app.get(format!("/api/v1/manufacturers/{id}"))
        .await
        .assert_ok()
        .assert_json_path("country", Value::Null)
        .assert_json_path("name", "Renamed Manufacturer")
        .assert_json_path(
            "name_history",
            json!([
                {"name": "First Manufacturer", "first_used": null},
                {"name": "Renamed Manufacturer", "first_used": "2000-06"}
            ]),
        );
    app.get("/api/v1/manufacturers?limit=1")
        .await
        .assert_ok()
        .assert_json_count_at("manufacturers", 1)
        .assert_json_path("manufacturers.0.id", id.to_string())
        .assert_json_path("next", id.to_string());
    app.get(format!("/api/v1/manufacturers?limit=1&after={id}"))
        .await
        .assert_ok()
        .assert_json_count_at("manufacturers", 1)
        .assert_json_path("manufacturers.0.id", second.record_id.to_string())
        .assert_json_path("next", Value::Null);
    app.get(format!("/api/v1/manufacturers/{id}/revisions?limit=1"))
        .await
        .assert_ok()
        .assert_json_count_at("revisions", 1)
        .assert_json_path("revisions.0.record.type", "manufacturer")
        .assert_json_path("revisions.0.record.name", "Renamed Manufacturer");
    for suffix in ["", "/revisions"] {
        app.get(format!("/api/v1/manufacturers/{}{suffix}", uuid7()))
            .await
            .assert_status(404);
    }
    for suffix in ["?limit=0", "?after=invalid", "?limit=1&limit=2"] {
        app.get(format!("/api/v1/manufacturers{suffix}"))
            .await
            .assert_status(400);
    }
    Ok(())
}

#[laravel::test]
async fn name_history_cannot_be_emptied_or_saved_from_a_stale_sheet(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Editor", Role::Contributor, true).await?;
    let id = create_manufacturer(&app, &author, "Original")
        .await?
        .record_id;
    let url = format!("/manufacturers/{id}/name-history");
    app.post(&url)
        .acting_as(&author)
        .json(json!({"version": "0", "name_history": []}))
        .await
        .assert_unprocessable();
    app.post(&url)
        .acting_as(&author)
        .json(json!({"version": "0", "name_history": [{"name": " ", "first_used": null}]}))
        .await
        .assert_unprocessable();
    let history = json!([
        {"name": "Original", "first_used": "1990"},
        {"name": "Restored Name", "first_used": "2002-06-14"}
    ]);
    app.post(&url)
        .acting_as(&author)
        .json(json!({"version": "0", "name_history": history}))
        .await
        .assert_redirect_to(format!("/manufacturers/{id}"));
    app.post(&url)
        .acting_as(&author)
        .json(json!({"version": "0", "name_history": [{"name": "Stale", "first_used": null}]}))
        .await
        .assert_unprocessable();
    app.get(format!("/api/v1/manufacturers/{id}"))
        .await
        .assert_ok()
        .assert_json_path("name", "Restored Name")
        .assert_json_path("name_history", history);
    app.assert_database_count("revisions", 2).await;
    Ok(())
}

#[laravel::test]
async fn saves_require_sign_in_current_terms_and_an_unbanned_contributor(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Editor", Role::Contributor, true).await?;
    app.get("/manufacturers/new").await.assert_status(302);
    app.post("/manufacturers")
        .form([("name", "Anonymous")])
        .await
        .assert_status(302);
    User::query()
        .filter(User::id.eq(author.id))
        .update()
        .terms_version("legacy")
        .await?;
    let author = User::find(author.id).await?.unwrap();
    app.get("/manufacturers/new")
        .acting_as(&author)
        .await
        .assert_redirect_to_route(
            app::http::handlers::onboarding::accept_terms_page,
            [("redirect", "/manufacturers/new")],
        );
    app.post("/manufacturers")
        .acting_as(&author)
        .json(json!({"name": "Outdated"}))
        .await
        .assert_status(422)
        .assert_json_path(
            "errors.terms_outdated.0",
            "Accept the current contributor terms before saving.",
        );
    let moderator = contributor("Moderator", Role::Moderator, true).await?;
    User::query()
        .filter(User::id.eq(author.id))
        .update()
        .terms_version(CURRENT_TERMS_VERSION)
        .banned_at(laravel::now())
        .banned_by(moderator.id)
        .await?;
    let author = User::find(author.id).await?.unwrap();
    app.post("/manufacturers")
        .acting_as(&author)
        .json(json!({"name": "Banned"}))
        .await
        .assert_status(422);
    app.assert_database_empty("manufacturers").await;
    app.assert_database_empty("revisions").await;
    Ok(())
}

#[laravel::test]
async fn review_lists_accepts_and_removes_creations_and_rejects_their_pending_edits(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Editor", Role::Contributor, false).await?;
    let other = contributor("Assistant", Role::Contributor, false).await?;
    let moderator = contributor("Moderator", Role::Moderator, true).await?;
    app.post("/manufacturers")
        .acting_as(&author)
        .form([("name", "Pending Manufacturer")])
        .await
        .assert_redirect_to("/settings?created=manufacturer#your-revisions");
    let creation = latest(&author).await?;
    let id = creation.record_id;
    app.get(format!("/api/v1/manufacturers/{id}"))
        .await
        .assert_status(404);
    app.get("/settings?created=manufacturer")
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("pending_creation_type", "manufacturer")
        .equals("revisions.revisions.0.record.type", "manufacturer")
        .equals("revisions.revisions.0.record.name", "Pending Manufacturer");
    app.get("/review")
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.record_type", "manufacturer")
        .equals("revisions.0.record_name", "Pending Manufacturer");
    app.post(format!("/revisions/{}/accept", creation.id))
        .acting_as(&moderator)
        .await
        .assert_status(302);
    app.get("/review?tab=recent")
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.record_type", "manufacturer")
        .equals("revisions.0.record_name", "Pending Manufacturer");
    app.get(format!("/api/v1/manufacturers/{id}"))
        .await
        .assert_ok();
    let pending = change_country(&app, &other, id, "0", "FR").await?;
    assert_eq!(pending.state, RevisionState::Pending);
    app.post(format!("/revisions/{}/reject", creation.id))
        .acting_as(&moderator)
        .form([("reason", "Duplicate")])
        .await
        .assert_status(302);
    app.get(format!("/api/v1/manufacturers/{id}"))
        .await
        .assert_status(410)
        .assert_json_path("error", "This Manufacturer was removed.");
    app.get(format!("/manufacturers/{id}"))
        .await
        .assert_status(410)
        .assert_inertia()
        .component("Manufacturers/Removed");
    app.get(format!("/api/v1/manufacturers/{id}/revisions"))
        .await
        .assert_ok()
        .assert_json_path("revisions.1.record.name", "Pending Manufacturer");
    app.get("/review?tab=rejected")
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.record_type", "manufacturer")
        .equals("revisions.0.record_name", "Pending Manufacturer");
    let pending = Revision::find(pending.id).await?.unwrap();
    assert_eq!(pending.state, RevisionState::Rejected);
    assert!(pending.rejected_with_record);
    app.assert_database_empty("manufacturer_name_histories")
        .await;
    Ok(())
}

#[laravel::test]
async fn review_keeps_superseded_name_history_and_can_undo_setting_and_clearing_country(
    app: Application,
) -> laravel::Result<()> {
    let trusted = contributor("Editor", Role::TrustedContributor, true).await?;
    let author = contributor("Assistant", Role::Contributor, false).await?;
    let moderator = contributor("Moderator", Role::Moderator, true).await?;
    let id = create_manufacturer(&app, &trusted, "Original")
        .await?
        .record_id;
    let pending_name = rename(&app, &author, id, "0", "Pending Name").await?;
    let pending_country = change_country(&app, &author, id, "0", "GB-ENG").await?;
    rename(&app, &trusted, id, "0", "Live Name").await?;
    app.post(format!("/revisions/{}/accept", pending_name.id))
        .acting_as(&moderator)
        .await
        .assert_status(302);
    let superseded = Revision::find(pending_name.id).await?.unwrap();
    assert_eq!(superseded.superseded_fields.0, ["name", "name_history"]);
    app.post(format!("/revisions/{}/accept", pending_country.id))
        .acting_as(&moderator)
        .await
        .assert_status(302);
    let api = format!("/api/v1/manufacturers/{id}");
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("country", "GB-ENG")
        .assert_json_path("name_history.1.name", "Live Name");
    app.post(format!("/revisions/{}/reject", pending_country.id))
        .acting_as(&moderator)
        .form([("reason", "Unknown country")])
        .await
        .assert_status(302);
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("country", Value::Null);
    change_country(&app, &trusted, id, "3", "FR").await?;
    let cleared = change_country(&app, &author, id, "4", "").await?;
    app.post(format!("/revisions/{}/accept", cleared.id))
        .acting_as(&moderator)
        .await
        .assert_status(302);
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("country", Value::Null);
    app.post(format!("/revisions/{}/reject", cleared.id))
        .acting_as(&moderator)
        .form([("reason", "Country was known")])
        .await
        .assert_status(302);
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("country", "FR");
    let rename = rename(&app, &author, id, "6", "Accepted Name").await?;
    app.post(format!("/revisions/{}/accept", rename.id))
        .acting_as(&moderator)
        .await
        .assert_status(302);
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("name", "Accepted Name")
        .assert_json_path("name_history.2.name", "Accepted Name");
    app.post(format!("/revisions/{}/reject", rename.id))
        .acting_as(&moderator)
        .form([("reason", "Incorrect name")])
        .await
        .assert_status(302);
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("name", "Live Name")
        .assert_json_path(
            "name_history",
            json!([
                {"name": "Original", "first_used": null},
                {"name": "Live Name", "first_used": "2000-06"}
            ]),
        );
    Ok(())
}

#[laravel::test]
async fn only_an_admin_can_delete_a_manufacturer_and_erase_its_revisions(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Editor", Role::TrustedContributor, true).await?;
    let _admin = contributor("Admin", Role::Admin, true).await?;
    let creation = create_manufacturer(&app, &author, "Erase Me").await?;
    let id = creation.record_id;
    app.command(&format!("delete-manufacturer {id} --as Editor"))
        .await
        .assert_failed();
    app.get(format!("/api/v1/manufacturers/{id}"))
        .await
        .assert_ok();
    app.command(&format!(
        "delete-manufacturer {id} --as Admin --reason Spam"
    ))
    .await
    .assert_successful();
    app.get(format!("/api/v1/manufacturers/{id}"))
        .await
        .assert_status(410);
    let erased = Revision::find(creation.id).await?.unwrap();
    assert!(erased.erased_at.is_some());
    assert!(erased.changes.0.is_empty());
    Ok(())
}
