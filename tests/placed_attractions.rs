use app::models::{
    Area, CURRENT_TERMS_VERSION, Change, MeetAndGreet, Park, RecordType, Restaurant, Revision,
    RevisionState, Ride, Role, Shop, Show, User, WalkThrough,
};
use laravel::db;
use laravel::db::sqlx::AssertSqlSafe;
use laravel::hash::Password;
use laravel::model::create;
use laravel::str::{Uuid, uuid7};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

#[derive(Clone, Copy)]
struct PlacedKind {
    record_type: RecordType,
    path: &'static str,
    key: &'static str,
    collection: &'static str,
    label: &'static str,
}

const KINDS: [PlacedKind; 6] = [
    PlacedKind {
        record_type: RecordType::Ride,
        path: "rides",
        key: "ride",
        collection: "rides",
        label: "Ride",
    },
    PlacedKind {
        record_type: RecordType::Show,
        path: "shows",
        key: "show",
        collection: "shows",
        label: "Show",
    },
    PlacedKind {
        record_type: RecordType::MeetAndGreet,
        path: "meet-and-greets",
        key: "meet_and_greet",
        collection: "meet_and_greets",
        label: "Meet & Greet",
    },
    PlacedKind {
        record_type: RecordType::WalkThrough,
        path: "walk-throughs",
        key: "walk_through",
        collection: "walk_throughs",
        label: "Walk-through",
    },
    PlacedKind {
        record_type: RecordType::Restaurant,
        path: "restaurants",
        key: "restaurant",
        collection: "restaurants",
        label: "Restaurant",
    },
    PlacedKind {
        record_type: RecordType::Shop,
        path: "shops",
        key: "shop",
        collection: "shops",
        label: "Shop",
    },
];

impl PlacedKind {
    fn payload(self, mut payload: Value) -> Value {
        if self.record_type == RecordType::Ride {
            payload["category"] = json!("flat");
        }
        payload
    }

    async fn version(self, id: Uuid) -> laravel::Result<Option<i64>> {
        Ok(match self.record_type {
            RecordType::Ride => Ride::find(id).await?.map(|record| record.version),
            RecordType::Show => Show::find(id).await?.map(|record| record.version),
            RecordType::MeetAndGreet => MeetAndGreet::find(id).await?.map(|record| record.version),
            RecordType::WalkThrough => WalkThrough::find(id).await?.map(|record| record.version),
            RecordType::Restaurant => Restaurant::find(id).await?.map(|record| record.version),
            RecordType::Shop => Shop::find(id).await?.map(|record| record.version),
            _ => unreachable!(),
        })
    }
}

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

async fn create_attraction(
    kind: PlacedKind,
    app: &Application,
    author: &User,
    payload: Value,
) -> laravel::Result<Revision> {
    app.post(format!("/{}", kind.path))
        .acting_as(author)
        .json(kind.payload(payload))
        .await
        .assert_status(302);
    latest_revision(kind.record_type, author).await
}

#[laravel::test]
async fn businesses_have_one_owner_and_only_parks_allow_areas(
    app: Application,
) -> laravel::Result<()> {
    let moderator = contributor("business-constraint-mod", Role::Moderator, true).await?;
    let (park, _) = create_park(&app, &moderator, "Park", &["Square"]).await?;
    let (hotel, district) = business_owners(&app, &moderator).await?;
    for kind in KINDS
        .into_iter()
        .filter(|kind| matches!(kind.record_type, RecordType::Restaurant | RecordType::Shop))
    {
        create_attraction(
            kind,
            &app,
            &moderator,
            json!({
                "park": park.record_id, "name": "Square Business"
            }),
        )
        .await?;
        for (change, constraint) in [
            ("park_id = NULL", "exactly_one_owner"),
            (
                "hotel_id = (SELECT id FROM hotels LIMIT 1)",
                "exactly_one_owner",
            ),
            (
                "district_id = (SELECT id FROM districts LIMIT 1)",
                "exactly_one_owner",
            ),
            (
                "park_id = NULL, hotel_id = (SELECT id FROM hotels LIMIT 1), district_id = (SELECT id FROM districts LIMIT 1)",
                "exactly_one_owner",
            ),
            (
                "park_id = NULL, hotel_id = (SELECT id FROM hotels LIMIT 1), area_id = (SELECT id FROM areas LIMIT 1)",
                "area_requires_park",
            ),
            (
                "park_id = NULL, district_id = (SELECT id FROM districts LIMIT 1), area_id = (SELECT id FROM areas LIMIT 1)",
                "area_requires_park",
            ),
        ] {
            let table = kind.collection;
            let error = db::default_connection()?
                .query(AssertSqlSafe(format!("UPDATE {table} SET {change}")))
                .statement()
                .await
                .expect_err("the database rejects invalid ownership");
            assert!(
                error.to_string().contains(&format!("{table}_{constraint}")),
                "{error}"
            );
        }
        for (owner, table) in [("hotel", &hotel), ("district", &district)] {
            create_attraction(
                kind,
                &app,
                &moderator,
                json!({
                    "owner": format!("{owner}:{}", table.record_id), "name": "Business"
                }),
            )
            .await?;
        }
    }
    for table in ["hotels", "districts"] {
        let error = db::default_connection()?
            .query(AssertSqlSafe(format!("DELETE FROM {table}")))
            .statement()
            .await
            .expect_err("the database rejects deleting a current owner");
        assert!(error.to_string().contains("foreign key"), "{error}");
    }
    Ok(())
}

#[laravel::test]
async fn business_owners_are_reviewable_and_listed_on_their_sheets(
    app: Application,
) -> laravel::Result<()> {
    let moderator = contributor("business-mod", Role::Moderator, true).await?;
    let novice = contributor("business-novice", Role::Contributor, false).await?;
    let (park, areas) = create_park(&app, &moderator, "Park", &["Square"]).await?;
    let (hotel, district) = business_owners(&app, &moderator).await?;
    let owners = [
        ("hotel", "Hotel", hotel),
        ("district", "District", district),
    ];
    for (owner, _, revision) in &owners {
        let id = revision.record_id;
        app.get(format!("/api/v1/{owner}s/{id}"))
            .await
            .assert_ok()
            .assert_json_path("restaurants", json!([]))
            .assert_json_path("shops", json!([]));
    }

    for kind in KINDS
        .into_iter()
        .filter(|kind| matches!(kind.record_type, RecordType::Restaurant | RecordType::Shop))
    {
        let path = kind.path;
        for (owner, owner_name, parent) in &owners {
            let parent_id = parent.record_id;
            let owner_value = format!("{owner}:{parent_id}");
            let expected_owner = json!({"type": owner, "id": parent_id, "name": owner_name});
            app.get(format!("/{owner}s/{parent_id}/{path}/new"))
                .acting_as(&moderator)
                .await
                .assert_ok()
                .assert_inertia()
                .equals("owner", expected_owner.clone());
            app.post(format!("/{path}"))
                .acting_as(&moderator)
                .json(
                    json!({"owner": owner_value, "area": areas[0].id, "name": "Invalid Business"}),
                )
                .await
                .assert_status(422);
            app.post(format!("/{path}"))
                .acting_as(&moderator)
                .json(json!({"owner": owner_value, "park": park.record_id, "name": "Two Owners"}))
                .await
                .assert_status(422);
            app.post(format!("/{path}"))
                .acting_as(&moderator)
                .json(json!({"owner": format!("{owner}:{}", uuid7()), "name": "Unknown Owner"}))
                .await
                .assert_status(422);
            let creation = create_attraction(
                kind,
                &app,
                &novice,
                json!({
                    "owner": owner_value, "name": "Business One",
                }),
            )
            .await?;
            let id = creation.record_id;
            assert_eq!(creation.state, RevisionState::Pending);
            app.get(format!("/api/v1/{path}/{id}"))
                .await
                .assert_not_found();
            app.post(format!("/revisions/{}/accept", creation.id))
                .acting_as(&moderator)
                .await
                .assert_redirect();
            app.get(format!("/api/v1/{path}/{id}"))
                .await
                .assert_ok()
                .assert_json_path("owner", expected_owner.clone());
            let list = app.get(format!("/api/v1/{path}")).await;
            list.assert_ok();
            let body: Value = serde_json::from_str(&list.text()).unwrap();
            assert!(
                body[path]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|row| row["id"] == json!(id) && row["owner"] == expected_owner)
            );
            app.get(format!("/{path}/{id}"))
                .await
                .assert_ok()
                .assert_inertia()
                .equals(format!("{}.owner", kind.key).as_str(), expected_owner);
            app.get(format!("/api/v1/{owner}s/{parent_id}"))
                .await
                .assert_ok()
                .assert_json_path(format!("{path}.0.id").as_str(), json!(id));
            app.get(format!("/{owner}s/{parent_id}"))
                .await
                .assert_ok()
                .assert_inertia()
                .equals(format!("businesses.{path}.0.id").as_str(), id.to_string());
            app.post(format!("/revisions/{}/reject", parent.id))
                .acting_as(&moderator)
                .json(json!({"reason": "Remove a place with businesses"}))
                .await
                .assert_status(422);

            let original = create_attraction(
                kind,
                &app,
                &moderator,
                json!({
                    "park": park.record_id, "area": areas[0].id, "name": "Business Two",
                }),
            )
            .await?;
            let id = original.record_id;
            let version = kind.version(id).await?.unwrap();
            app.post(format!("/{path}/{id}/details"))
                .acting_as(&novice)
                .json(json!({"owner": owner_value, "version": version.to_string()}))
                .await
                .assert_redirect();
            let change = latest_revision(kind.record_type, &novice).await?;
            assert_eq!(change.state, RevisionState::Pending);
            app.get(format!("/api/v1/{path}/{id}"))
                .await
                .assert_ok()
                .assert_json_path("owner.type", json!("park"))
                .assert_json_path("area.id", json!(areas[0].id));
            app.post(format!("/revisions/{}/accept", change.id))
                .acting_as(&moderator)
                .await
                .assert_redirect();
            app.get(format!("/api/v1/{path}/{id}"))
                .await
                .assert_ok()
                .assert_json_path("owner.type", json!(owner))
                .assert_json_path("area", Value::Null);
            app.post(format!("/revisions/{}/reject", change.id))
                .acting_as(&moderator)
                .json(json!({"reason": "Restore the Park and Area"}))
                .await
                .assert_redirect();
            app.get(format!("/api/v1/{path}/{id}"))
                .await
                .assert_ok()
                .assert_json_path("owner.type", json!("park"))
                .assert_json_path("area.id", json!(areas[0].id));
        }
    }
    Ok(())
}

async fn business_owners(
    app: &Application,
    moderator: &User,
) -> laravel::Result<(Revision, Revision)> {
    app.post("/resorts")
        .acting_as(moderator)
        .form([("name", "Resort"), ("country", "GB-ENG")])
        .await
        .assert_redirect();
    let resort = latest_revision(RecordType::Resort, moderator)
        .await?
        .record_id;
    app.post(format!("/resorts/{resort}/hotels"))
        .acting_as(moderator)
        .form([("name", "Hotel")])
        .await
        .assert_redirect();
    app.post(format!("/resorts/{resort}/districts"))
        .acting_as(moderator)
        .form([("name", "District")])
        .await
        .assert_redirect();
    Ok((
        latest_revision(RecordType::Hotel, moderator).await?,
        latest_revision(RecordType::District, moderator).await?,
    ))
}

fn high_api_allowance() -> Application {
    app::testing::configure()
        .with_env("API_REQUESTS_PER_MINUTE", "120")
        .create()
}

#[laravel::test(app = high_api_allowance)]
async fn approved_contributor_creates_and_edits_each_kind_live(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("show-author", Role::Contributor, true).await?;
    for kind in KINDS {
        let path = kind.path;
        let (park_rev, areas) =
            create_park(&app, &author, "Stage World", &["Main Square", "Lakeside"]).await?;
        let park_id = park_rev.record_id;
        let main_square = areas.iter().find(|a| a.name == "Main Square").unwrap();
        let lakeside = areas.iter().find(|a| a.name == "Lakeside").unwrap();

        let response = app
            .post(format!("/{path}"))
            .acting_as(&author)
            .json(kind.payload(json!({
                "park": park_id.to_string(),
                "area": main_square.id.to_string(),
                "name": "Stunt Spectacular",
                "status": "operating",
                "began": "2018-05",
            })))
            .await;
        response.assert_status(302);
        let attraction_revision = latest_revision(kind.record_type, &author).await?;
        let attraction_id = attraction_revision.record_id;
        assert_eq!(attraction_revision.state, RevisionState::Accepted);
        response.assert_redirect_to(format!("/{path}/{attraction_id}"));

        // Public API returns 200 with shared shape.
        let api_attraction = app.get(format!("/api/v1/{path}/{attraction_id}")).await;
        api_attraction.assert_ok();
        let body: Value = serde_json::from_str(&api_attraction.text()).unwrap();
        assert_eq!(body["name"], "Stunt Spectacular");
        assert_eq!(body["park"]["id"], park_id.to_string());
        assert_eq!(body["area"]["id"], main_square.id.to_string());
        assert_eq!(body["status_history"][0]["status"], "operating");
        assert_eq!(body["status_history"][0]["began"], "2018-05");
        assert_eq!(body["name_history"][0]["name"], "Stunt Spectacular");

        // Wrong kind routes return 404; malformed IDs return 400.
        for other in KINDS.into_iter().filter(|other| other.path != path) {
            app.get(format!("/api/v1/{}/{attraction_id}", other.path))
                .await
                .assert_not_found();
            app.get(format!("/api/v1/{}/{attraction_id}/revisions", other.path))
                .await
                .assert_not_found();
        }
        app.get(format!("/api/v1/{path}/{park_id}"))
            .await
            .assert_status(404);
        app.get(format!("/api/v1/{path}/not-a-uuid"))
            .await
            .assert_status(400);
        app.get(format!("/api/v1/{path}/not-a-uuid/revisions"))
            .await
            .assert_status(400);

        // Rename Show, update Area, update Status.
        let version = kind.version(attraction_id).await?.unwrap();
        app.post(format!("/{path}/{attraction_id}/name"))
            .acting_as(&author)
            .json(json!({
                "name": "Stunt Spectacular Live",
                "operation": "rename",
                "first_used": "2024",
                "version": version.to_string(),
            }))
            .await
            .assert_status(302);

        let version = kind.version(attraction_id).await?.unwrap();
        app.post(format!("/{path}/{attraction_id}/details"))
            .acting_as(&author)
            .json(json!({
                "area": lakeside.id.to_string(),
                "version": version.to_string(),
            }))
            .await
            .assert_status(302);

        // Moving a Show to another Park is refused.
        let (other_park, other_areas) =
            create_park(&app, &author, "Other Park", &["Other Area"]).await?;
        let version = kind.version(attraction_id).await?.unwrap();
        let move_resp = app
            .post(format!("/{path}/{attraction_id}/details"))
            .acting_as(&author)
            .json(json!({
                "park": other_park.record_id.to_string(),
                "version": version.to_string(),
            }))
            .await;
        move_resp.assert_status(422);
        let body: Value = serde_json::from_str(&move_resp.text()).unwrap();
        let err = assert_field_error(move_resp.session("errors"), Some(body), "park");
        assert!(err.contains("Park"), "got: {err}");

        let area_resp = app
            .post(format!("/{path}/{attraction_id}/details"))
            .acting_as(&author)
            .json(json!({
                "area": other_areas[0].id,
                "version": version.to_string(),
            }))
            .await;
        area_resp.assert_status(422);
        let body: Value = serde_json::from_str(&area_resp.text()).unwrap();
        assert!(
            assert_field_error(area_resp.session("errors"), Some(body), "area").contains("Park")
        );

        let updated: Value = serde_json::from_str(
            &app.get(format!("/api/v1/{path}/{attraction_id}"))
                .await
                .text(),
        )
        .unwrap();
        assert_eq!(updated["name"], "Stunt Spectacular Live");
        assert_eq!(updated["area"]["id"], lakeside.id.to_string());
        assert_eq!(updated["name_history"].as_array().unwrap().len(), 2);

        // Revisions endpoint returns shared public shape.
        let revs = app
            .get(format!("/api/v1/{path}/{attraction_id}/revisions"))
            .await;
        revs.assert_ok();
        let rev_body: Value = serde_json::from_str(&revs.text()).unwrap();
        assert_eq!(rev_body["revisions"].as_array().unwrap().len(), 3);
    }

    Ok(())
}

#[laravel::test]
async fn pending_attractions_are_reviewed_and_preserve_superseded_histories(
    app: Application,
) -> laravel::Result<()> {
    let trusted = contributor("trusted-mod", Role::Moderator, true).await?;
    let novice = contributor("novice-contrib", Role::Contributor, false).await?;
    for kind in KINDS {
        let path = kind.path;
        let (park_rev, _) = create_park(&app, &trusted, "Review Park", &[]).await?;
        let park_id = park_rev.record_id;

        // Novice creates a Pending Show.
        let create_resp = app
            .post(format!("/{path}"))
            .acting_as(&novice)
            .json(kind.payload(json!({
                "park": park_id.to_string(),
                "name": "Night Parade",
                "status": "operating",
                "began": "2020",
            })))
            .await;
        create_resp.assert_redirect_to(format!("/settings?created={}#your-revisions", kind.key));
        let pending_rev = latest_revision(kind.record_type, &novice).await?;
        let attraction_id = pending_rev.record_id;
        assert_eq!(pending_rev.state, RevisionState::Pending);
        assert!(kind.version(attraction_id).await?.is_none());

        // Appears in review queue and "Your Revisions".
        let queue = app.get("/review").acting_as(&trusted).await;
        queue.assert_ok();
        assert!(queue.text().contains("Night Parade"));
        queue
            .assert_inertia()
            .equals("revisions.0.record_type", kind.key);
        let settings = app.get("/settings").acting_as(&novice).await;
        settings.assert_ok();
        assert!(settings.text().contains("Night Parade"));
        settings
            .assert_inertia()
            .equals("revisions.revisions.0.record.type", kind.key)
            .equals("pending_creation_type", Value::Null);
        app.get(format!("/settings?created={}", kind.key))
            .acting_as(&novice)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("pending_creation_type", kind.key);

        // Moderator accepts the Pending Show -> goes live.
        app.post(format!("/revisions/{}/accept", pending_rev.id))
            .acting_as(&trusted)
            .await
            .assert_status(302);
        assert!(kind.version(attraction_id).await?.is_some());

        // Novice submits Pending Name History and Status History edits, then trusted supersedes them.
        let version = kind.version(attraction_id).await?.unwrap();
        app.post(format!("/{path}/{attraction_id}/name-history"))
            .acting_as(&novice)
            .json(json!({
                "name_history": [
                    { "name": "Evening Parade", "first_used": "2019" },
                    { "name": "Night Parade", "first_used": "2020" }
                ],
                "version": version.to_string(),
            }))
            .await
            .assert_status(302);
        let pending_name_rev = latest_revision(kind.record_type, &novice).await?;
        assert_eq!(pending_name_rev.state, RevisionState::Pending);

        app.post(format!("/{path}/{attraction_id}/status-history"))
            .acting_as(&novice)
            .json(json!({
                "status_history": [
                    { "status": "operating", "began": "2020" },
                    { "status": "refurbishing", "began": "2024" }
                ],
                "version": version.to_string(),
            }))
            .await
            .assert_status(302);
        let pending_status_rev = latest_revision(kind.record_type, &novice).await?;
        assert_eq!(pending_status_rev.state, RevisionState::Pending);

        // Trusted edits both histories live -> supersedes novice's pending revisions.
        app.post(format!("/{path}/{attraction_id}/name-history"))
            .acting_as(&trusted)
            .json(json!({
                "name_history": [
                    { "name": "Twilight Parade", "first_used": "2018" },
                    { "name": "Night Parade", "first_used": "2020" }
                ],
                "version": version.to_string(),
            }))
            .await
            .assert_status(302);
        let version = kind.version(attraction_id).await?.unwrap();
        app.post(format!("/{path}/{attraction_id}/status-history"))
            .acting_as(&trusted)
            .json(json!({
                "status_history": [
                    { "status": "operating", "began": "2020" },
                    { "status": "closed", "began": "2025" }
                ],
                "version": version.to_string(),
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

        app.get("/review?tab=recent")
            .acting_as(&trusted)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("revisions.0.record_type", kind.key)
            .equals("revisions.0.superseded_fields.0", "status_history");

        // Reject a previously Accepted, Superseded edit without reverting the current history.
        app.post(format!("/revisions/{}/reject", pending_status_rev.id))
            .acting_as(&trusted)
            .json(json!({ "reason": "Superseded by the current history" }))
            .await
            .assert_status(302);
        app.get("/review?tab=rejected")
            .acting_as(&trusted)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("revisions.0.record_type", kind.key)
            .equals("revisions.0.superseded_fields.0", "status_history");

        let current: Value = serde_json::from_str(
            &app.get(format!("/api/v1/{path}/{attraction_id}"))
                .await
                .text(),
        )
        .unwrap();
        assert_eq!(current["name_history"][0]["name"], "Twilight Parade");
        assert_eq!(current["status_history"][1]["status"], "closed");
    }

    Ok(())
}

#[laravel::test]
async fn each_kind_can_be_removed_and_deleted_by_an_admin(app: Application) -> laravel::Result<()> {
    let admin = contributor("show-admin", Role::Admin, true).await?;
    for kind in KINDS {
        let path = kind.path;
        let (park_rev, _) = create_park(&app, &admin, "Removal Park", &[]).await?;
        let park_id = park_rev.record_id;

        let rev1 = create_attraction(
            kind,
            &app,
            &admin,
            json!({ "park": park_id.to_string(), "name": "Water Show" }),
        )
        .await?;
        let first = rev1.record_id;

        // Rejecting Accepted creation removes the Show -> 410 on web & API.
        app.post(format!("/revisions/{}/reject", rev1.id))
            .acting_as(&admin)
            .json(json!({ "reason": "Duplicate" }))
            .await
            .assert_status(302);

        app.get(format!("/api/v1/{path}/{}", uuid7()))
            .await
            .assert_not_found();
        let api_410 = app.get(format!("/api/v1/{path}/{first}")).await;
        api_410.assert_status(410);
        let body: Value = serde_json::from_str(&api_410.text()).unwrap();
        assert_eq!(body["error"], format!("This {} was removed.", kind.label));
        assert!(body["removed_at"].as_str().is_some());

        app.get(format!("/{path}/{first}")).await.assert_status(410);
        app.get(format!("/api/v1/{path}/{first}/revisions"))
            .await
            .assert_ok();

        // Admin Delete command erases the Show and its Revisions' contents.
        let rev2 = create_attraction(
            kind,
            &app,
            &admin,
            json!({ "park": park_id.to_string(), "name": "Fireworks" }),
        )
        .await?;
        let second = rev2.record_id;
        app.command(&format!(
            "delete-{} {second} --as show-admin --reason \"Test deletion\"",
            kind.key.replace('_', "-")
        ))
        .await
        .assert_successful();
        assert!(kind.version(second).await?.is_none());
        app.get(format!("/api/v1/{path}/{second}"))
            .await
            .assert_status(410);
        let erased = Revision::find(rev2.id).await?.unwrap();
        assert!(erased.erased_at.is_some());
        assert!(erased.changes.0.is_empty());
    }

    Ok(())
}

#[laravel::test]
async fn each_kind_blocks_removing_its_area_or_park(app: Application) -> laravel::Result<()> {
    let mod_user = contributor("guard-mod", Role::Moderator, true).await?;
    for kind in KINDS {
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

        let attraction_revision = create_attraction(
            kind,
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
        let revisions = Revision::query().count().await?;
        let changes = Change::query().count().await?;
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
        assert_eq!(
            Revision::query().count().await?,
            revisions,
            "the refused save added a Revision ({})",
            kind.label
        );
        assert_eq!(
            Change::query().count().await?,
            changes,
            "the refused save added a Change Feed entry ({})",
            kind.label
        );

        // The database itself refuses deleting the areas row (no cascade).
        let theatre_id = theatre.id;
        let db_err = db::query!("DELETE FROM areas WHERE id = {theatre_id}")
            .statement()
            .await
            .expect_err("database must refuse deleting an areas row tagged by a Show");
        assert!(
            db_err
                .to_string()
                .contains(&format!("{}_area_id_fkey", kind.collection))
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
        app.post(format!("/revisions/{}/reject", attraction_revision.id))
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
    }

    Ok(())
}

#[laravel::test]
async fn api_lists_attractions_with_park_filter_and_cursor_paging(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("list-author", Role::Contributor, true).await?;
    for kind in KINDS.into_iter().skip(1) {
        let path = kind.path;
        let empty = app.get(format!("/api/v1/{path}")).await;
        empty.assert_ok();
        let empty: Value = serde_json::from_str(&empty.text()).unwrap();
        assert_eq!(empty[kind.collection], json!([]));
        assert!(empty["next"].is_null());

        let (park1, _) = create_park(&app, &author, "Park One", &[]).await?;
        let (park2, _) = create_park(&app, &author, "Park Two", &[]).await?;

        let s1 = create_attraction(
            kind,
            &app,
            &author,
            json!({ "park": park1.record_id.to_string(), "name": "Alpha Show" }),
        )
        .await?;
        let s2 = create_attraction(
            kind,
            &app,
            &author,
            json!({ "park": park1.record_id.to_string(), "name": "Beta Show" }),
        )
        .await?;
        let s3 = create_attraction(
            kind,
            &app,
            &author,
            json!({ "park": park2.record_id.to_string(), "name": "Gamma Show" }),
        )
        .await?;

        // Filter by park.
        let filtered: Value = serde_json::from_str(
            &app.get(format!("/api/v1/{path}?park={}", park1.record_id))
                .await
                .text(),
        )
        .unwrap();
        let names: Vec<&str> = filtered[kind.collection]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, vec!["Alpha Show", "Beta Show"]);
        assert!(filtered["next"].is_null());

        // Cursor paging.
        let page1: Value =
            serde_json::from_str(&app.get(format!("/api/v1/{path}?limit=2")).await.text()).unwrap();
        assert_eq!(page1[kind.collection].as_array().unwrap().len(), 2);
        let cursor = page1["next"].as_str().expect("next cursor");
        assert_eq!(cursor, s2.record_id.to_string());

        let page2: Value = serde_json::from_str(
            &app.get(format!("/api/v1/{path}?limit=2&after={cursor}"))
                .await
                .text(),
        )
        .unwrap();
        assert_eq!(page2[kind.collection].as_array().unwrap().len(), 1);
        assert_eq!(page2[kind.collection][0]["id"], s3.record_id.to_string());
        assert!(page2["next"].is_null());

        // Browse endpoints report has_shows and list park's shows.
        let browse_destinations: Value =
            serde_json::from_str(&app.get("/browse/destinations").await.text()).unwrap();
        let p1 = browse_destinations["destinations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == park1.record_id.to_string())
            .unwrap();
        assert_eq!(p1[format!("has_{}", kind.collection)], true);

        let browse_attractions: Value = serde_json::from_str(
            &app.get(format!("/browse/parks/{}/{path}", park1.record_id))
                .await
                .text(),
        )
        .unwrap();
        assert_eq!(
            browse_attractions[kind.collection]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            browse_attractions[kind.collection][0]["id"],
            s1.record_id.to_string()
        );
    }

    Ok(())
}
