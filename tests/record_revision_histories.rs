use app::models::{CURRENT_TERMS_VERSION, RecordType, Revision, Role, User};
use laravel::hash::Password;
use laravel::model::create;
use laravel::str::{Uuid, uuid7};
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
        review_passed_at: laravel::now(),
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

async fn create_record(
    app: &Application,
    author: &User,
    path: &str,
    record_type: RecordType,
    payload: Value,
) -> laravel::Result<Revision> {
    app.post(path)
        .acting_as(author)
        .json(payload)
        .await
        .assert_status(302);
    latest(record_type).await
}

async fn assert_revision_history(
    app: &Application,
    author: &User,
    admin: &User,
    creation: Revision,
    path: &str,
    wrong_type: Uuid,
    delete_command: &str,
) -> laravel::Result<()> {
    let id = creation.record_id;
    let api = format!("/api/v1{path}/{id}/revisions");
    for missing in [wrong_type, uuid7()] {
        app.get(format!("/api/v1{path}/{missing}/revisions"))
            .await
            .assert_not_found();
    }

    app.post(format!("{path}/{id}/name"))
        .acting_as(author)
        .form([
            ("name", "Renamed"),
            ("operation", "rename"),
            ("version", "0"),
        ])
        .await
        .assert_status(302);
    let edit = latest(creation.record_type).await?;
    assert_ne!(edit.id, creation.id);
    let first = app.get(format!("{api}?limit=1")).await;
    first
        .assert_ok()
        .assert_json_count_at("revisions", 1)
        .assert_json_path("revisions.0.id", edit.id.to_string())
        .assert_json_path("revisions.0.record.id", id.to_string())
        .assert_json_path("revisions.0.record.type", json!(creation.record_type))
        .assert_json_path("revisions.0.record.name", "Renamed")
        .assert_json_path("revisions.0.author", "history_author")
        .assert_json_path("revisions.0.state", "accepted")
        .assert_json_path("next", edit.id.to_string());
    let cursor = first.json()["next"]
        .as_str()
        .expect("the next cursor")
        .to_owned();
    app.get(format!("{api}?limit=1&after={cursor}"))
        .await
        .assert_ok()
        .assert_json_count_at("revisions", 1)
        .assert_json_path("revisions.0.id", creation.id.to_string())
        .assert_json_path("next", Value::Null);
    app.get(format!("{api}?after={}", creation.id))
        .await
        .assert_ok()
        .assert_json_count_at("revisions", 0)
        .assert_json_path("next", Value::Null);
    app.get(format!("{path}/{id}"))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.revisions.0.id", edit.id.to_string())
        .equals("revisions.revisions.0.state", "accepted")
        .equals("revisions.revisions.0.rejected_reason", Value::Null);

    app.post(format!("/revisions/{}/reject", edit.id))
        .acting_as(admin)
        .form([("reason", "Incorrect name")])
        .await
        .assert_redirect_to("/review?tab=recent");
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_path("revisions.0.id", edit.id.to_string())
        .assert_json_path("revisions.0.state", "rejected")
        .assert_json_path("revisions.0.rejected_reason", "Incorrect name");
    app.get(format!("{path}/{id}"))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.revisions.0.id", edit.id.to_string())
        .equals("revisions.revisions.0.state", "rejected")
        .equals("revisions.revisions.0.rejected_reason", "Incorrect name");

    app.post(format!("/revisions/{}/reject", creation.id))
        .acting_as(admin)
        .form([("reason", "Duplicate record")])
        .await
        .assert_redirect_to("/review?tab=recent");
    app.get(&api)
        .await
        .assert_ok()
        .assert_json_count_at("revisions", 2)
        .assert_json_path("revisions.1.state", "rejected")
        .assert_json_path("revisions.1.rejected_reason", "Duplicate record");
    app.get(format!("{path}/{id}"))
        .await
        .assert_status(410)
        .assert_inertia()
        .equals("revisions.revisions.1.id", creation.id.to_string())
        .equals("revisions.revisions.1.state", "rejected")
        .equals("revisions.revisions.1.rejected_reason", "Duplicate record");

    app.command(&format!(
        "{delete_command} {id} --as history_admin --reason Copyright"
    ))
    .await
    .assert_successful();
    let deleted = app.get(&api).await;
    deleted.assert_ok().assert_json_count_at("revisions", 2);
    for revision in deleted.json()["revisions"].as_array().unwrap() {
        assert_eq!(revision["record"]["name"], Value::Null);
        assert_eq!(revision["author"], Value::Null);
        assert_eq!(revision["created_at"], Value::Null);
        assert_eq!(revision["state"], "rejected");
        assert_eq!(revision["withdrawn"], false);
        assert_eq!(revision["superseded_fields"], json!([]));
        assert_eq!(revision["erased_by"], "history_admin");
        assert!(
            revision["erased_at"]
                .as_str()
                .is_some_and(|at| at.ends_with('Z'))
        );
        assert_eq!(revision["rejected_reason"], "Copyright");
        assert!(revision.get("changes").is_none());
    }
    Ok(())
}

#[laravel::test]
async fn new_record_types_have_public_revision_histories(app: Application) -> laravel::Result<()> {
    let author = contributor("history_author", Role::TrustedContributor).await?;
    let admin = contributor("history_admin", Role::Admin).await?;
    let park = create_record(
        &app,
        &author,
        "/parks",
        RecordType::Park,
        json!({"name": "Park", "country": "GB-ENG"}),
    )
    .await?;
    let ride = create_record(
        &app,
        &author,
        "/rides",
        RecordType::Ride,
        json!({"name": "Ride", "park": park.record_id, "category": "dark"}),
    )
    .await?;
    let manufacturer = create_record(
        &app,
        &author,
        "/manufacturers",
        RecordType::Manufacturer,
        json!({"name": "Manufacturer"}),
    )
    .await?;
    let ride_model = create_record(
        &app,
        &author,
        "/ride-models",
        RecordType::RideModel,
        json!({"name": "Ride Model", "manufacturer": manufacturer.record_id}),
    )
    .await?;
    let operator = create_record(
        &app,
        &author,
        "/operators",
        RecordType::Operator,
        json!({"name": "Operator"}),
    )
    .await?;
    for (record, path, command) in [
        (ride, "/rides", "delete-ride"),
        (ride_model, "/ride-models", "delete-ride-model"),
        (manufacturer, "/manufacturers", "delete-manufacturer"),
        (operator, "/operators", "delete-operator"),
    ] {
        assert_revision_history(&app, &author, &admin, record, path, park.record_id, command)
            .await?;
    }
    Ok(())
}

#[laravel::test]
async fn resort_hotel_and_district_have_public_revision_histories(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("history_author", Role::TrustedContributor).await?;
    let admin = contributor("history_admin", Role::Admin).await?;
    let resort = create_record(
        &app,
        &author,
        "/resorts",
        RecordType::Resort,
        json!({"name": "Resort", "country": "GB-ENG"}),
    )
    .await?;
    let resort_id = resort.record_id;
    let hotel = create_record(
        &app,
        &author,
        &format!("/resorts/{resort_id}/hotels"),
        RecordType::Hotel,
        json!({"name": "Hotel"}),
    )
    .await?;
    let district = create_record(
        &app,
        &author,
        &format!("/resorts/{resort_id}/districts"),
        RecordType::District,
        json!({"name": "District"}),
    )
    .await?;
    let hotel_id = hotel.record_id;
    for (record, path, wrong_type, command) in [
        (hotel, "/hotels", resort_id, "delete-hotel"),
        (district, "/districts", resort_id, "delete-district"),
        (resort, "/resorts", hotel_id, "delete-resort"),
    ] {
        assert_revision_history(&app, &author, &admin, record, path, wrong_type, command).await?;
    }
    Ok(())
}

#[laravel::test]
async fn your_revisions_filters_erased_edits_as_rejected(app: Application) -> laravel::Result<()> {
    let author = contributor("history_author", Role::TrustedContributor).await?;
    let admin = contributor("history_admin", Role::Admin).await?;
    let creation = create_record(
        &app,
        &author,
        "/manufacturers",
        RecordType::Manufacturer,
        json!({"name": "Manufacturer"}),
    )
    .await?;
    let id = creation.record_id;
    app.post(format!("/manufacturers/{id}/name"))
        .acting_as(&author)
        .form([
            ("name", "Renamed"),
            ("operation", "rename"),
            ("version", "0"),
        ])
        .await
        .assert_redirect_to(format!("/manufacturers/{id}"));
    let edit = latest(RecordType::Manufacturer).await?;
    let path = format!("/settings/revisions?record_id={id}");
    app.get(format!("{path}&state=accepted"))
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_json_count_at("revisions", 2)
        .assert_json_path("revisions.0.id", edit.id.to_string())
        .assert_json_path("revisions.1.id", creation.id.to_string());

    app.command(&format!(
        "delete-manufacturer {id} --as {} --reason Copyright",
        admin.username.as_deref().unwrap()
    ))
    .await
    .assert_successful();
    app.get(format!("{path}&state=accepted"))
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_json_count_at("revisions", 0);
    app.get(format!("{path}&state=rejected"))
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_json_count_at("revisions", 2)
        .assert_json_path("revisions.0.id", edit.id.to_string())
        .assert_json_path("revisions.0.state", "rejected")
        .assert_json_path("revisions.1.id", creation.id.to_string())
        .assert_json_path("revisions.1.state", "rejected");
    Ok(())
}
