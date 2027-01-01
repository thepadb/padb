use app::models::{RecordType, Revision, Role, User};
use laravel::db;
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

async fn resort(app: &Application, user: &User, name: &str) -> laravel::Result<Revision> {
    app.post("/resorts")
        .acting_as(user)
        .form([("name", name), ("country", "GB-ENG")])
        .await
        .assert_redirect();
    latest(user).await
}

async fn hotel(
    app: &Application,
    user: &User,
    resort: Uuid,
    name: &str,
) -> laravel::Result<Revision> {
    app.post(format!("/resorts/{resort}/hotels"))
        .acting_as(user)
        .form([("name", name)])
        .await
        .assert_redirect();
    latest(user).await
}

#[laravel::test]
async fn hotels_list_is_empty_when_no_hotels_exist(app: Application) {
    app.get("/api/v1/hotels")
        .await
        .assert_ok()
        .assert_exact_json(json!({"hotels": [], "next": null}));
}

#[laravel::test]
async fn hotels_are_paged_and_filtered_by_resort(app: Application) -> laravel::Result<()> {
    let admin = contributor("Hoteladmin", Role::Admin, true).await?;
    let first = resort(&app, &admin, "First Resort").await?.record_id;
    let second = resort(&app, &admin, "Second Resort").await?.record_id;
    let a = hotel(&app, &admin, first, "A Hotel").await?.record_id;
    hotel(&app, &admin, second, "Other Hotel").await?;
    let b = hotel(&app, &admin, first, "B Hotel").await?.record_id;

    app.get(format!("/api/v1/hotels?resort={first}&limit=1"))
        .await
        .assert_ok()
        .assert_json_count_at("hotels", 1)
        .assert_json_path("hotels.0.id", a.to_string())
        .assert_json_path("next", a.to_string());
    app.get(format!("/api/v1/hotels?resort={first}&limit=1&after={a}"))
        .await
        .assert_ok()
        .assert_json_count_at("hotels", 1)
        .assert_json_path("hotels.0.id", b.to_string())
        .assert_json_path("next", Value::Null);
    app.get(format!("/api/v1/hotels/{a}"))
        .await
        .assert_ok()
        .assert_json_path("resort_id", first.to_string())
        .assert_json_path("name_history.0.name", "A Hotel")
        .assert_json_count_at("status_history", 0);
    app.get(format!("/api/v1/resorts/{first}"))
        .await
        .assert_ok()
        .assert_json_count_at("hotels", 2)
        .assert_json_path("hotels.0.id", a.to_string())
        .assert_json_path("hotels.1.id", b.to_string());
    for query in ["resort=", "resort=invalid", "after=invalid", "limit=0"] {
        app.get(format!("/api/v1/hotels?{query}"))
            .await
            .assert_status(400);
    }
    app.get(format!("/api/v1/hotels/{}", uuid7()))
        .await
        .assert_status(404);
    Ok(())
}

#[laravel::test]
async fn hotel_creation_and_in_place_edits_follow_review(app: Application) -> laravel::Result<()> {
    let moderator = contributor("Hotelmoderator", Role::Moderator, true).await?;
    let editor = contributor("Hoteleditor", Role::Contributor, false).await?;
    let resort = resort(&app, &moderator, "Hollowmere Resort")
        .await?
        .record_id;
    let parent = format!("/resorts/{resort}-hollowmere-resort");
    let response = app
        .get(format!("{parent}/hotels/new"))
        .acting_as(&editor)
        .await;
    let props = response.assert_ok().assert_inertia();
    assert_eq!(props.page().component, "Hotels/New");
    props.equals("resort.id", resort.to_string());
    let add = format!("{parent}/hotels");
    app.post(&add)
        .acting_as(&editor)
        .json(json!({"name": " "}))
        .await
        .assert_unprocessable();
    app.post(&add)
        .acting_as(&editor)
        .json(json!({
            "name_history": [{"name": "Old Hotel", "first_used": "1990"}],
            "status_history": [{"status": "operating", "began": "1990"}]
        }))
        .await
        .assert_redirect_to("/settings?created=hotel#your-revisions");
    let creation = latest(&editor).await?;
    assert_eq!(creation.record_type, RecordType::Hotel);
    let id = creation.record_id;
    let page = format!("/hotels/{id}-old-slug");
    app.get(&page).await.assert_status(404);
    app.get("/review")
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.record_type", "hotel")
        .equals("revisions.0.can_accept", true);
    app.post(format!("/revisions/{}/accept", creation.id))
        .acting_as(&moderator)
        .await
        .assert_redirect_to("/review");

    let response = app.get(&page).await;
    let props = response.assert_ok().assert_inertia();
    assert_eq!(props.page().component, "Hotels/Show");
    props
        .equals("hotel.name", "Old Hotel")
        .equals("hotel.status_history.0.began", "1990")
        .equals("resort.id", resort.to_string())
        .equals("removal_revision", Value::Null);
    app.get(&page)
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("removal_revision", creation.id.to_string());
    app.get(&parent)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("hotels.0.name", "Old Hotel");

    app.post(format!("{page}/name"))
        .acting_as(&editor)
        .form([
            ("name", "New Hotel"),
            ("operation", "rename"),
            ("version", "0"),
        ])
        .await
        .assert_redirect_to(&page);
    let rename = latest(&editor).await?;
    app.get(&page)
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("pending_revisions", 1)
        .equals("hotel.name", "Old Hotel");
    app.post(format!("/revisions/{}/accept", rename.id))
        .acting_as(&moderator)
        .await
        .assert_redirect_to("/review");
    app.post(format!("{page}/status"))
        .acting_as(&editor)
        .json(json!({"status": "closed", "operation": "add", "version": "0"}))
        .await
        .assert_unprocessable();
    app.post(format!("{page}/status"))
        .acting_as(&editor)
        .form([("status", "closed"), ("operation", "add"), ("version", "1")])
        .await
        .assert_redirect_to(&page);
    let close = latest(&editor).await?;
    app.post(format!("/revisions/{}/reject", close.id))
        .acting_as(&moderator)
        .form([("reason", "Still operating")])
        .await
        .assert_redirect();
    app.get(format!("/api/v1/hotels/{id}"))
        .await
        .assert_ok()
        .assert_json_path("name", "New Hotel")
        .assert_json_path("name_history.1.name", "New Hotel")
        .assert_json_path("status_history.0.status", "operating")
        .assert_json_count_at("status_history", 1);
    app.get(format!("/api/v1/hotels/{id}/revisions"))
        .await
        .assert_ok()
        .assert_json_path("revisions.0.record.type", "hotel");
    Ok(())
}

#[laravel::test]
async fn removing_a_resort_requires_removing_its_hotels_first(
    app: Application,
) -> laravel::Result<()> {
    let admin = contributor("Hoteladmin", Role::Admin, true).await?;
    let resort = resort(&app, &admin, "Hollowmere Resort").await?;
    let hotel = hotel(&app, &admin, resort.record_id, "Hotel").await?;
    let removal = format!("/revisions/{}/reject", resort.id);
    app.post(&removal)
        .acting_as(&admin)
        .json(json!({"reason": "Duplicate"}))
        .await
        .assert_unprocessable();
    app.command(&format!(
        "delete-resort {} --as Hoteladmin",
        resort.record_id
    ))
    .await
    .assert_failed();

    let hotel_id = hotel.record_id;
    app.post(format!("/revisions/{}/reject", hotel.id))
        .acting_as(&admin)
        .form([("reason", "Duplicate")])
        .await
        .assert_redirect_to("/review?tab=recent");
    app.get(format!("/api/v1/hotels/{hotel_id}"))
        .await
        .assert_status(410);
    let response = app.get(format!("/hotels/{hotel_id}-hotel")).await;
    assert_eq!(
        response
            .assert_status(410)
            .assert_inertia()
            .page()
            .component,
        "Hotels/Removed"
    );
    app.get(format!("/api/v1/resorts/{}", resort.record_id))
        .await
        .assert_ok()
        .assert_json_count_at("hotels", 0);
    app.post(&removal)
        .acting_as(&admin)
        .form([("reason", "Duplicate")])
        .await
        .assert_redirect_to("/review?tab=recent");
    Ok(())
}

#[laravel::test]
async fn database_requires_a_real_resort_for_each_hotel(_app: Application) -> laravel::Result<()> {
    let id = uuid7();
    for (resort_id, message) in [
        (None, "null value in column \"resort_id\""),
        (Some(uuid7()), "violates foreign key constraint"),
    ] {
        let error = db::query!(
            "INSERT INTO hotels (id, name, resort_id, created_at, updated_at)
             VALUES ({id}, 'A Hotel', {resort_id}, now(), now())"
        )
        .statement()
        .await
        .expect_err("the database should refuse a Hotel without a real Resort");
        assert!(error.to_string().contains(message), "{error}");
    }
    Ok(())
}
