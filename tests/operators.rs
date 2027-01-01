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
        .filter(Revision::record_type.eq(RecordType::Operator))
        .filter(Revision::contributor_id.eq(author.id))
        .order_by(Revision::id.desc())
        .first()
        .await?
        .expect("an Operator Revision"))
}

async fn create_operator(
    app: &Application,
    author: &User,
    name: &str,
) -> laravel::Result<Revision> {
    app.post("/operators")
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
    app.post(format!("/operators/{id}/country"))
        .acting_as(author)
        .form([("version", version), ("country", country)])
        .await
        .assert_redirect_to(format!("/operators/{id}"));
    latest(author).await
}

async fn rename(
    app: &Application,
    author: &User,
    id: Uuid,
    version: &str,
    name: &str,
) -> laravel::Result<Revision> {
    app.post(format!("/operators/{id}/name"))
        .acting_as(author)
        .form([
            ("name", name),
            ("operation", "rename"),
            ("first_used", "2000-06"),
            ("version", version),
        ])
        .await
        .assert_redirect_to(format!("/operators/{id}"));
    latest(author).await
}

#[laravel::test]
async fn live_forms_and_cursor_paged_public_api(app: Application) -> laravel::Result<()> {
    let author = contributor("Editor", Role::TrustedContributor, true).await?;
    app.get("/operators/new")
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Operators/New");
    app.get("/operators")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Operators/Index");
    app.get("/api/v1/operators")
        .await
        .assert_ok()
        .assert_json_count_at("operators", 0);
    let first = create_operator(&app, &author, "First Operator").await?;
    let second = create_operator(&app, &author, "Second Operator").await?;
    let id = first.record_id;
    rename(&app, &author, id, "0", "Renamed Operator").await?;
    app.get(format!("/operators/{id}"))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Operators/Show")
        .equals("operator.name", "Renamed Operator")
        .equals("version", "1");
    app.get(format!("/api/v1/operators/{id}"))
        .await
        .assert_ok()
        .assert_json_path("country", Value::Null)
        .assert_json_path("name", "Renamed Operator")
        .assert_json_path(
            "name_history",
            json!([
                {"name": "First Operator", "first_used": null},
                {"name": "Renamed Operator", "first_used": "2000-06"}
            ]),
        );
    app.get("/api/v1/operators?limit=1")
        .await
        .assert_ok()
        .assert_json_count_at("operators", 1)
        .assert_json_path("operators.0.id", id.to_string())
        .assert_json_path("next", id.to_string());
    app.get(format!("/api/v1/operators?limit=1&after={id}"))
        .await
        .assert_ok()
        .assert_json_count_at("operators", 1)
        .assert_json_path("operators.0.id", second.record_id.to_string())
        .assert_json_path("next", Value::Null);
    app.get(format!("/api/v1/operators/{id}/revisions?limit=1"))
        .await
        .assert_ok()
        .assert_json_count_at("revisions", 1)
        .assert_json_path("revisions.0.record.type", "operator")
        .assert_json_path("revisions.0.record.name", "Renamed Operator");
    for suffix in ["", "/revisions"] {
        app.get(format!("/api/v1/operators/{}{suffix}", uuid7()))
            .await
            .assert_status(404);
    }
    for suffix in ["?limit=0", "?after=invalid", "?limit=1&limit=2"] {
        app.get(format!("/api/v1/operators{suffix}"))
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
    let id = create_operator(&app, &author, "Original").await?.record_id;
    let url = format!("/operators/{id}/name-history");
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
        .assert_redirect_to(format!("/operators/{id}"));
    app.post(&url)
        .acting_as(&author)
        .json(json!({"version": "0", "name_history": [{"name": "Stale", "first_used": null}]}))
        .await
        .assert_unprocessable();
    app.get(format!("/api/v1/operators/{id}"))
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
    app.get("/operators/new").await.assert_status(302);
    app.post("/operators")
        .form([("name", "Anonymous")])
        .await
        .assert_status(302);
    User::query()
        .filter(User::id.eq(author.id))
        .update()
        .terms_version("legacy")
        .await?;
    let author = User::find(author.id).await?.unwrap();
    app.get("/operators/new")
        .acting_as(&author)
        .await
        .assert_redirect_to_route(
            app::http::handlers::onboarding::accept_terms_page,
            [("redirect", "/operators/new")],
        );
    app.post("/operators")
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
    app.post("/operators")
        .acting_as(&author)
        .json(json!({"name": "Banned"}))
        .await
        .assert_status(422);
    app.assert_database_empty("operators").await;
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
    app.post("/operators")
        .acting_as(&author)
        .form([("name", "Pending Operator")])
        .await
        .assert_redirect_to("/settings?created=operator#your-revisions");
    let creation = latest(&author).await?;
    let id = creation.record_id;
    app.get(format!("/api/v1/operators/{id}"))
        .await
        .assert_status(404);
    app.get("/settings?created=operator")
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("pending_creation_type", "operator")
        .equals("revisions.revisions.0.record.type", "operator")
        .equals("revisions.revisions.0.record.name", "Pending Operator");
    app.get("/review")
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.record_type", "operator")
        .equals("revisions.0.record_name", "Pending Operator");
    app.post(format!("/revisions/{}/accept", creation.id))
        .acting_as(&moderator)
        .await
        .assert_status(302);
    app.get("/review?tab=recent")
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.record_type", "operator")
        .equals("revisions.0.record_name", "Pending Operator");
    app.get(format!("/api/v1/operators/{id}")).await.assert_ok();
    let pending = change_country(&app, &other, id, "0", "FR").await?;
    assert_eq!(pending.state, RevisionState::Pending);
    app.post(format!("/revisions/{}/reject", creation.id))
        .acting_as(&moderator)
        .form([("reason", "Duplicate")])
        .await
        .assert_status(302);
    app.get(format!("/api/v1/operators/{id}"))
        .await
        .assert_status(410)
        .assert_json_path("error", "This Operator was removed.");
    app.get(format!("/operators/{id}"))
        .await
        .assert_status(410)
        .assert_inertia()
        .component("Operators/Removed");
    app.get(format!("/api/v1/operators/{id}/revisions"))
        .await
        .assert_ok()
        .assert_json_path("revisions.1.record.name", "Pending Operator");
    app.get("/review?tab=rejected")
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.record_type", "operator")
        .equals("revisions.0.record_name", "Pending Operator");
    let pending = Revision::find(pending.id).await?.unwrap();
    assert_eq!(pending.state, RevisionState::Rejected);
    assert!(pending.rejected_with_record);
    app.assert_database_empty("operator_name_histories").await;
    Ok(())
}

#[laravel::test]
async fn review_keeps_superseded_name_history_and_can_undo_setting_and_clearing_country(
    app: Application,
) -> laravel::Result<()> {
    let trusted = contributor("Editor", Role::TrustedContributor, true).await?;
    let author = contributor("Assistant", Role::Contributor, false).await?;
    let moderator = contributor("Moderator", Role::Moderator, true).await?;
    let id = create_operator(&app, &trusted, "Original").await?.record_id;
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
    let api = format!("/api/v1/operators/{id}");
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
async fn only_an_admin_can_delete_an_operator_and_erase_its_revisions(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Editor", Role::TrustedContributor, true).await?;
    let _admin = contributor("Admin", Role::Admin, true).await?;
    let creation = create_operator(&app, &author, "Erase Me").await?;
    let id = creation.record_id;
    app.command(&format!("delete-operator {id} --as Editor"))
        .await
        .assert_failed();
    app.get(format!("/api/v1/operators/{id}")).await.assert_ok();
    app.command(&format!("delete-operator {id} --as Admin --reason Spam"))
        .await
        .assert_successful();
    app.get(format!("/api/v1/operators/{id}"))
        .await
        .assert_status(410);
    let erased = Revision::find(creation.id).await?.unwrap();
    assert!(erased.erased_at.is_some());
    assert!(erased.changes.0.is_empty());
    Ok(())
}

async fn create_park(app: &Application, author: &User, name: &str) -> laravel::Result<Uuid> {
    app.post("/parks")
        .acting_as(author)
        .json(json!({"name": name, "country": "GB-ENG", "status": "operating"}))
        .await
        .assert_status(302);
    Ok(Revision::query()
        .filter(Revision::record_type.eq(RecordType::Park))
        .filter(Revision::contributor_id.eq(author.id))
        .order_by(Revision::id.desc())
        .first()
        .await?
        .expect("a Park Revision")
        .record_id)
}

async fn latest_park_revision(author: &User) -> laravel::Result<Revision> {
    Ok(Revision::query()
        .filter(Revision::record_type.eq(RecordType::Park))
        .filter(Revision::contributor_id.eq(author.id))
        .order_by(Revision::id.desc())
        .first()
        .await?
        .expect("a Park Revision"))
}

async fn save_history(
    app: &Application,
    author: &User,
    park: Uuid,
    version: &str,
    history: Value,
) -> laravel::Result<Revision> {
    app.post(format!("/parks/{park}/operator-history"))
        .acting_as(author)
        .json(json!({"version": version, "operator_history": history}))
        .await
        .assert_status(302);
    latest_park_revision(author).await
}

async fn history_of(app: &Application, park: Uuid) -> Value {
    app.get(format!("/api/v1/parks/{park}"))
        .await
        .assert_ok()
        .json()["operator_history"]
        .clone()
}

#[laravel::test]
async fn operator_history_is_saved_whole_and_listed_on_the_operator(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Editor", Role::TrustedContributor, true).await?;
    let first = create_operator(&app, &author, "First Operator")
        .await?
        .record_id;
    let second = create_operator(&app, &author, "Second Operator")
        .await?
        .record_id;
    let park = create_park(&app, &author, "Lakeside").await?;
    assert_eq!(history_of(&app, park).await, json!([]));

    let old = json!({"operator": first, "took_over": "1979"});
    let new = json!({"operator": second, "took_over": "2001-05"});
    let revision = save_history(&app, &author, park, "0", json!([old, new])).await?;
    let entry = |id: Uuid, name: &str, took_over: &str| json!({"operator": {"id": id, "name": name}, "took_over": took_over});
    assert_eq!(
        history_of(&app, park).await,
        json!([
            entry(first, "First Operator", "1979"),
            entry(second, "Second Operator", "2001-05")
        ])
    );
    assert_eq!(
        revision.changes.0["operator_history"]["added"][1]["operator"]["name"],
        "Second Operator"
    );
    let parks = |operator: Uuid| {
        let app = &app;
        async move {
            let response = app.get(format!("/operators/{operator}")).await;
            let page = response.assert_ok().assert_inertia();
            page.prop("parks").cloned().expect("parks")
        }
    };
    assert_eq!(
        parks(first).await,
        json!([{"id": park, "name": "Lakeside", "current": false, "from": "1979", "until": "2001-05"}])
    );
    assert_eq!(
        parks(second).await,
        json!([{"id": park, "name": "Lakeside", "current": true, "from": "2001-05", "until": null}])
    );

    // A rename alone changes no entry
    rename(&app, &author, first, "0", "Renamed Operator").await?;
    app.post(format!("/parks/{park}/operator-history"))
        .acting_as(&author)
        .json(json!({"version": "1", "operator_history": [old, new]}))
        .await
        .assert_status(422)
        .assert_json_path("errors.save.0", "This save changes nothing.");
    assert_eq!(latest_park_revision(&author).await?.id, revision.id);
    save_history(&app, &author, park, "1", json!([])).await?;
    assert_eq!(history_of(&app, park).await, json!([]));
    assert_eq!(parks(first).await, json!([]));
    Ok(())
}

#[laravel::test]
async fn operator_history_refuses_operators_that_are_not_published(
    app: Application,
) -> laravel::Result<()> {
    let trusted = contributor("Editor", Role::TrustedContributor, true).await?;
    let author = contributor("Assistant", Role::Contributor, false).await?;
    let _admin = contributor("Admin", Role::Admin, true).await?;
    let pending = create_operator(&app, &author, "Pending Operator")
        .await?
        .record_id;
    let removed = create_operator(&app, &trusted, "Removed Operator")
        .await?
        .record_id;
    app.command(&format!(
        "delete-operator {removed} --as Admin --reason Spam"
    ))
    .await
    .assert_successful();
    let park = create_park(&app, &trusted, "Lakeside").await?;
    let path = format!("/parks/{park}/operator-history");

    for (operator, message) in [
        (json!(pending), "Choose an existing Operator."),
        (json!(removed), "Choose an existing Operator."),
        (json!(uuid7()), "Choose an existing Operator."),
        (json!("nobody"), "Choose an existing Operator."),
        (Value::Null, "Choose an Operator."),
    ] {
        app.post(&path)
            .acting_as(&trusted)
            .json(json!({"version": "0", "operator_history": [{"operator": operator}]}))
            .await
            .assert_status(422)
            .assert_json_path("errors.operator_history.0", message);
    }
    app.post(&path)
        .acting_as(&trusted)
        .json(json!({"version": "0", "operator_history": null}))
        .await
        .assert_status(422);
    assert_eq!(history_of(&app, park).await, json!([]));
    Ok(())
}

#[laravel::test]
async fn an_operator_named_by_a_park_cannot_be_rejected(app: Application) -> laravel::Result<()> {
    let author = contributor("Editor", Role::Contributor, false).await?;
    let trusted = contributor("Trusted", Role::TrustedContributor, true).await?;
    let moderator = contributor("Moderator", Role::Moderator, true).await?;
    let creation = create_operator(&app, &author, "Named Operator").await?;
    let id = creation.record_id;
    app.post(format!("/revisions/{}/accept", creation.id))
        .acting_as(&moderator)
        .await
        .assert_status(302);
    let park = create_park(&app, &trusted, "Lakeside").await?;
    save_history(&app, &trusted, park, "0", json!([{"operator": id}])).await?;

    app.post(format!("/revisions/{}/reject", creation.id))
        .acting_as(&moderator)
        .json(json!({"reason": "Duplicate"}))
        .await
        .assert_status(422)
        .assert_json_path(
            "errors.revision.0",
            "These Parks still name this Operator in their Operator History: Lakeside. Take it out of their Operator History first.",
        );
    app.get(format!("/api/v1/operators/{id}")).await.assert_ok();

    save_history(&app, &trusted, park, "1", json!([])).await?;
    app.post(format!("/revisions/{}/reject", creation.id))
        .acting_as(&moderator)
        .json(json!({"reason": "Duplicate"}))
        .await
        .assert_status(302);
    app.get(format!("/api/v1/operators/{id}"))
        .await
        .assert_status(410);
    Ok(())
}

#[laravel::test]
async fn operator_history_is_reviewed_as_status_history_is(
    app: Application,
) -> laravel::Result<()> {
    let trusted = contributor("Editor", Role::TrustedContributor, true).await?;
    let author = contributor("Assistant", Role::Contributor, false).await?;
    let moderator = contributor("Moderator", Role::Moderator, true).await?;
    let _admin = contributor("Admin", Role::Admin, true).await?;
    let first = create_operator(&app, &trusted, "First Operator")
        .await?
        .record_id;
    let second = create_operator(&app, &trusted, "Second Operator")
        .await?
        .record_id;
    let park = create_park(&app, &trusted, "Lakeside").await?;
    let names = |history: Value| {
        history
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["operator"]["name"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };

    // Accept and Reject
    let pending = save_history(&app, &author, park, "0", json!([{"operator": first}])).await?;
    assert_eq!(history_of(&app, park).await, json!([]));
    app.post(format!("/revisions/{}/accept", pending.id))
        .acting_as(&moderator)
        .await
        .assert_status(302);
    assert_eq!(names(history_of(&app, park).await), ["First Operator"]);
    app.post(format!("/revisions/{}/reject", pending.id))
        .acting_as(&moderator)
        .form([("reason", "Wrong Operator")])
        .await
        .assert_status(302);
    assert_eq!(history_of(&app, park).await, json!([]));

    // Superseded by a later live save
    let stale = save_history(&app, &author, park, "2", json!([{"operator": first}])).await?;
    save_history(&app, &trusted, park, "2", json!([{"operator": second}])).await?;
    app.post(format!("/revisions/{}/accept", stale.id))
        .acting_as(&moderator)
        .await
        .assert_status(302);
    let stale = Revision::find(stale.id).await?.unwrap();
    assert_eq!(stale.superseded_fields.0, ["operator_history"]);
    assert_eq!(names(history_of(&app, park).await), ["Second Operator"]);

    // Undo that would restore a Deleted Operator skips the list
    let replaced = save_history(&app, &author, park, "3", json!([{"operator": first}])).await?;
    app.post(format!("/revisions/{}/accept", replaced.id))
        .acting_as(&moderator)
        .await
        .assert_status(302);
    app.command(&format!(
        "delete-operator {second} --as Admin --reason Spam"
    ))
    .await
    .assert_successful();
    app.post(format!("/revisions/{}/reject", replaced.id))
        .acting_as(&moderator)
        .form([("reason", "Wrong Operator")])
        .await
        .assert_status(302);
    assert_eq!(names(history_of(&app, park).await), ["First Operator"]);
    let replaced = Revision::find(replaced.id).await?.unwrap();
    assert_eq!(replaced.kept_fields.0, ["operator_history"]);
    Ok(())
}
