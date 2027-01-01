use app::models::{
    CURRENT_TERMS_VERSION, Event, Occurrence, OccurrenceMember, RecordType, Revision, Role, User,
};
use laravel::db;
use laravel::db::{Values, col};
use laravel::hash::Password;
use laravel::model::create;
use laravel::str::{Uuid, uuid7};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

struct Kind {
    record_type: RecordType,
    name: &'static str,
    label: &'static str,
    path: &'static str,
    table: &'static str,
}

macro_rules! kind {
    ($record_type:ident, $label:literal, $path:literal, $name:literal, $table:literal) => {
        Kind {
            record_type: RecordType::$record_type,
            name: $name,
            label: $label,
            path: $path,
            table: $table,
        }
    };
}

const KINDS: [Kind; 6] = [
    kind!(Ride, "Ride", "rides", "ride", "rides"),
    kind!(Show, "Show", "shows", "show", "shows"),
    kind!(
        MeetAndGreet,
        "Meet & Greet",
        "meet-and-greets",
        "meet_and_greet",
        "meet_and_greets"
    ),
    kind!(
        WalkThrough,
        "Walk-through",
        "walk-throughs",
        "walk_through",
        "walk_throughs"
    ),
    kind!(
        Restaurant,
        "Restaurant",
        "restaurants",
        "restaurant",
        "restaurants"
    ),
    kind!(Shop, "Shop", "shops", "shop", "shops"),
];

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

async fn park(app: &Application, author: &User, name: &str) -> laravel::Result<Uuid> {
    app.post("/parks")
        .acting_as(author)
        .json(json!({"name": name, "country": "GB-ENG"}))
        .await
        .assert_status(302);
    Ok(latest(author, RecordType::Park).await?.record_id)
}

/// The creation of a record of `kind` at `park`, Pending when its author hasn't passed review.
async fn record(
    app: &Application,
    author: &User,
    kind: &Kind,
    park: Uuid,
) -> laravel::Result<Revision> {
    let mut body = json!({"park": park, "name": format!("The {}", kind.name)});
    if kind.record_type == RecordType::Ride {
        body["category"] = json!("flat");
    }
    app.post(format!("/{}", kind.path))
        .acting_as(author)
        .json(body)
        .await
        .assert_status(302);
    latest(author, kind.record_type).await
}

async fn event(
    app: &Application,
    author: &User,
    park: Uuid,
    name: &str,
    occurrences: Value,
) -> laravel::Result<Uuid> {
    app.post("/events")
        .acting_as(author)
        .json(
            json!({"park": park, "name": name, "season": "halloween", "occurrences": occurrences}),
        )
        .await
        .assert_status(302);
    Ok(latest(author, RecordType::Event).await?.record_id)
}

async fn save(app: &Application, author: &User, id: Uuid, occurrences: Value) -> TestResponse {
    let version = Event::find(id)
        .await
        .unwrap()
        .expect("an Event")
        .version
        .to_string();
    app.post(format!("/events/{id}/occurrences"))
        .acting_as(author)
        .json(json!({"version": version, "occurrences": occurrences}))
        .await
}

async fn read(app: &Application, path: String) -> Value {
    app.get(path).await.assert_ok().json().clone()
}

async fn review(app: &Application, reviewer: &User, revision: &Revision, action: &str) {
    app.post(format!("/revisions/{}/{action}", revision.id))
        .acting_as(reviewer)
        .form([("reason", "Never ran")])
        .await
        .assert_status(302);
}

fn member(kind: &Kind, id: Uuid) -> Value {
    json!({"kind": kind.name, "id": id})
}

fn errors(response: &TestResponse) -> String {
    response.json()["errors"].to_string()
}

#[laravel::test]
async fn each_kind_is_seasonal_while_an_occurrence_lists_it(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("editor", Role::TrustedContributor).await?;
    let park = park(&app, &author, "Live Park").await?;
    for kind in &KINDS {
        let id = record(&app, &author, kind, park).await?.record_id;
        let detail = format!("/api/v1/{}/{id}", kind.path);
        let body = read(&app, detail.clone()).await;
        assert_eq!(body["seasonal"], false, "{}", kind.name);
        assert_eq!(body["occurrences"], json!([]));

        let night = event(
            &app,
            &author,
            park,
            &format!("{} Nights", kind.name),
            json!([
                {"start": "2025-09-26", "end": "2025-11-02", "members": [member(kind, id)]},
                {"start": "2024", "members": [member(kind, id)]},
            ]),
        )
        .await?;
        let saved = read(&app, format!("/api/v1/events/{night}")).await["occurrences"].clone();
        assert_eq!(
            saved[0]["members"],
            json!([{"id": id, "kind": kind.name, "name": format!("The {}", kind.name)}])
        );
        let event = json!({"id": night, "name": format!("{} Nights", kind.name)});
        let expected = json!([
            {"id": saved[1]["id"], "event": event, "start": "2024", "end": null},
            {"id": saved[0]["id"], "event": event, "start": "2025-09-26", "end": "2025-11-02"},
        ]);
        let body = read(&app, detail.clone()).await;
        assert_eq!(body["seasonal"], true, "{}", kind.name);
        assert_eq!(body["occurrences"], expected);
        let list = read(&app, format!("/api/v1/{}", kind.path)).await;
        assert_eq!(list[kind.table][0]["seasonal"], true, "{list}");

        // Removing one Occurrence, then the Event
        save(
            &app,
            &author,
            night,
            json!([{"id": saved[0]["id"], "start": "2025", "members": [member(kind, id)]}]),
        )
        .await
        .assert_status(302);
        let body = read(&app, detail.clone()).await;
        assert_eq!(body["occurrences"].as_array().map(Vec::len), Some(1));
        save(&app, &author, night, json!([]))
            .await
            .assert_status(302);
        assert_eq!(read(&app, detail.clone()).await["seasonal"], false);
        save(
            &app,
            &author,
            night,
            json!([{"start": "2025", "members": [member(kind, id)]}]),
        )
        .await
        .assert_status(302);
        assert_eq!(read(&app, detail.clone()).await["seasonal"], true);
        let creation = latest(&author, RecordType::Event).await?;
        let first = Revision::query()
            .filter(Revision::record_id.eq(creation.record_id))
            .order_by(Revision::id)
            .first()
            .await?
            .expect("the creation");
        review(&app, &author_moderator(kind).await?, &first, "reject").await;
        let body = read(&app, detail).await;
        assert_eq!(body["seasonal"], false, "{}", kind.name);
        assert_eq!(body["occurrences"], json!([]));
    }
    Ok(())
}

async fn author_moderator(kind: &Kind) -> laravel::Result<User> {
    contributor(&format!("moderator_{}", kind.name), Role::Moderator).await
}

#[laravel::test]
async fn members_elsewhere_pending_removed_unknown_or_repeated_are_refused(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("editor", Role::TrustedContributor).await?;
    let newcomer = contributor("newcomer", Role::Contributor).await?;
    let moderator = contributor("moderator", Role::Moderator).await?;
    let here = park(&app, &author, "Here").await?;
    let elsewhere = park(&app, &author, "Elsewhere").await?;
    let night = event(&app, &author, here, "Fright Nights", json!([])).await?;
    for kind in &KINDS {
        let label = kind.label;
        let local = record(&app, &author, kind, here).await?.record_id;
        let away = record(&app, &author, kind, elsewhere).await?.record_id;
        let pending = record(&app, &newcomer, kind, here).await?.record_id;
        let removed = record(&app, &author, kind, here).await?;
        review(&app, &moderator, &removed, "reject").await;
        for (members, reason) in [
            (
                vec![member(kind, away)],
                format!("{label} “The {}” is at another Park.", kind.name),
            ),
            (vec![member(kind, pending)], format!("{label} {pending}")),
            (
                vec![member(kind, removed.record_id)],
                format!("{label} {}", removed.record_id),
            ),
            (
                vec![member(kind, uuid7())],
                format!("isn’t a current {label}"),
            ),
            (
                vec![member(kind, local), member(kind, local)],
                format!("{label} “The {}” is listed more than once.", kind.name),
            ),
        ] {
            let response = save(
                &app,
                &author,
                night,
                json!([{"start": "2024", "members": members}]),
            )
            .await;
            response.assert_status(422);
            let errors = errors(&response);
            assert!(
                errors.contains("Occurrence 1: ") && errors.contains(&reason),
                "{errors}"
            );
        }
    }
    assert!(OccurrenceMember::query().get().await?.is_empty());
    Ok(())
}

#[laravel::test]
async fn the_editor_is_offered_each_member_with_its_area(app: Application) -> laravel::Result<()> {
    let author = contributor("editor", Role::TrustedContributor).await?;
    let park = park(&app, &author, "Live Park").await?;
    app.post(format!("/parks/{park}/areas"))
        .acting_as(&author)
        .json(json!({"version": "0", "areas": [{"name": "Pier"}]}))
        .await
        .assert_status(302);
    let area = read(&app, format!("/api/v1/parks/{park}")).await["areas"][0]["id"].clone();
    for area in [area, Value::Null] {
        app.post("/shops")
            .acting_as(&author)
            .json(json!({"park": park, "area": area, "name": "Gifts"}))
            .await
            .assert_status(302);
    }
    let night = event(&app, &author, park, "Fright Nights", json!([])).await?;
    app.get(format!("/events/{night}"))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("park_members.0.area", "Pier")
        .equals("park_members.1.area", Value::Null);
    Ok(())
}

#[laravel::test]
async fn members_are_part_of_the_occurrences_list_field_in_review(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("newcomer", Role::Contributor).await?;
    let trusted = contributor("editor", Role::TrustedContributor).await?;
    let moderator = contributor("moderator", Role::Moderator).await?;
    let park = park(&app, &trusted, "Live Park").await?;
    let shop = &KINDS[5];
    let creation = record(&app, &trusted, shop, park).await?;
    let id = creation.record_id;
    let detail = format!("/api/v1/shops/{id}");
    let night = event(
        &app,
        &trusted,
        park,
        "Fright Nights",
        json!([{"start": "2024"}]),
    )
    .await?;
    let created = latest(&trusted, RecordType::Event).await?;
    assert!(!format!("{:?}", created.changes).contains("members"));
    let occurrence =
        read(&app, format!("/api/v1/events/{night}")).await["occurrences"][0]["id"].clone();
    let listing = json!([{"id": occurrence, "start": "2024", "members": [member(shop, id)]}]);

    save(&app, &author, night, listing.clone())
        .await
        .assert_status(302);
    assert_eq!(read(&app, detail.clone()).await["seasonal"], false);
    let pending = latest(&author, RecordType::Event).await?;
    review(&app, &moderator, &pending, "accept").await;
    assert_eq!(read(&app, detail.clone()).await["seasonal"], true);

    // A member can't be Removed while listed, and the refusal names the Events
    let response = app
        .post(format!("/revisions/{}/reject", creation.id))
        .acting_as(&moderator)
        .json(json!({"reason": "Never ran"}))
        .await;
    response.assert_status(422);
    assert!(
        errors(&response).contains("Fright Nights"),
        "{}",
        errors(&response)
    );
    app.get(detail.clone()).await.assert_ok();

    review(&app, &moderator, &pending, "reject").await;
    assert_eq!(read(&app, detail.clone()).await["seasonal"], false);

    // Once Removed, a Pending listing of it can't be Accepted
    save(&app, &author, night, listing).await.assert_status(302);
    let pending = latest(&author, RecordType::Event).await?;
    review(&app, &moderator, &creation, "reject").await;
    let response = app
        .post(format!("/revisions/{}/accept", pending.id))
        .acting_as(&moderator)
        .json(json!({}))
        .await;
    response.assert_status(422);
    assert!(
        errors(&response).contains("Occurrence 1: Shop"),
        "{}",
        errors(&response)
    );
    assert_eq!(OccurrenceMember::query().get().await?.len(), 0);
    Ok(())
}

#[laravel::test]
async fn businesses_cannot_change_owner_while_listed_in_an_occurrence(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("newcomer", Role::Contributor).await?;
    let moderator = contributor("moderator", Role::Moderator).await?;
    let home = park(&app, &moderator, "Home Park").await?;
    let destination = park(&app, &moderator, "Other Park").await?;
    let owner = format!("park:{destination}");

    for kind in &KINDS[4..] {
        let id = record(&app, &moderator, kind, home).await?.record_id;
        let details = format!("/{}/{id}/details", kind.path);
        let api = format!("/api/v1/{}/{id}", kind.path);
        let edit = json!({"version": "0", "owner": owner});
        app.post(&details)
            .acting_as(&author)
            .json(edit.clone())
            .await
            .assert_redirect();
        let pending = latest(&author, kind.record_type).await?;

        let night = event(
            &app,
            &moderator,
            home,
            "Fright Nights",
            json!([{"start": "2024", "members": [member(kind, id)]}]),
        )
        .await?;
        let message = format!(
            "Occurrences of these Events still list this {}: Fright Nights. Remove it from them before changing its owner.",
            kind.label
        );
        app.post(&details)
            .acting_as(&moderator)
            .json(edit)
            .await
            .assert_status(422)
            .assert_json_path("errors.owner.0", json!(message));
        app.post(format!("/revisions/{}/accept", pending.id))
            .acting_as(&moderator)
            .json(json!({}))
            .await
            .assert_status(422)
            .assert_json_path("errors.revision.0", json!(message));
        assert_eq!(read(&app, api.clone()).await["owner"]["id"], json!(home));

        save(&app, &moderator, night, json!([]))
            .await
            .assert_redirect();
        review(&app, &moderator, &pending, "accept").await;
        assert_eq!(read(&app, api).await["owner"]["id"], json!(destination));
    }
    Ok(())
}

#[laravel::test]
async fn undoing_an_unlisting_leaves_a_since_removed_member_out(
    app: Application,
) -> laravel::Result<()> {
    let trusted = contributor("editor", Role::TrustedContributor).await?;
    let moderator = contributor("moderator", Role::Moderator).await?;
    let park = park(&app, &trusted, "Live Park").await?;
    let shop = &KINDS[5];
    let creation = record(&app, &trusted, shop, park).await?;
    let night = event(
        &app,
        &trusted,
        park,
        "Fright Nights",
        json!([{"start": "2024", "members": [member(shop, creation.record_id)]}]),
    )
    .await?;
    let path = format!("/api/v1/events/{night}");
    let occurrence = read(&app, path.clone()).await["occurrences"][0]["id"].clone();
    save(
        &app,
        &trusted,
        night,
        json!([{"id": occurrence, "start": "2024"}]),
    )
    .await
    .assert_status(302);
    let unlisting = latest(&trusted, RecordType::Event).await?;
    review(&app, &moderator, &creation, "reject").await;

    review(&app, &moderator, &unlisting, "reject").await;

    assert_eq!(
        read(&app, path).await["occurrences"][0]["members"],
        json!([])
    );
    Ok(())
}

/// A member row written around the models, with each of `members` set.
fn row(occurrence: Uuid, members: &[(&str, Uuid)]) -> Values {
    members.iter().fold(
        Values::new().set("occurrence_id", occurrence),
        |row, (column, id)| row.set(column, *id),
    )
}

#[laravel::test]
async fn database_guards_members(app: Application) -> laravel::Result<()> {
    let author = contributor("editor", Role::TrustedContributor).await?;
    let park = park(&app, &author, "Live Park").await?;
    let night = event(
        &app,
        &author,
        park,
        "Fright Nights",
        json!([{"start": "2024"}]),
    )
    .await?;
    let occurrence = Occurrence::query()
        .filter(Occurrence::event_id.eq(night))
        .first()
        .await?
        .expect("an Occurrence")
        .id;
    let mut ids = Vec::new();
    for kind in &KINDS {
        let id = record(&app, &author, kind, park).await?.record_id;
        let column = format!("{}_id", kind.name);
        db::table("occurrence_members")
            .insert(row(occurrence, &[(column.as_str(), id)]))
            .await?;
        let repeated = db::table("occurrence_members")
            .insert(row(occurrence, &[(column.as_str(), id)]))
            .await
            .expect_err("each pair is unique");
        assert!(repeated.to_string().contains("unique"), "{repeated}");
        let held = db::table(kind.table)
            .filter(col("id").eq(id))
            .delete()
            .await
            .expect_err("a member can't be deleted");
        assert!(held.to_string().contains("foreign key"), "{held}");
        ids.push((column, id));
    }

    for members in [
        vec![],
        vec![(ids[0].0.as_str(), ids[0].1), (ids[1].0.as_str(), ids[1].1)],
    ] {
        let refused = db::table("occurrence_members")
            .insert(row(occurrence, &members))
            .await
            .expect_err("exactly one is set");
        assert!(
            refused
                .to_string()
                .contains("occurrence_members_exactly_one"),
            "{refused}"
        );
    }

    db::table("occurrences")
        .filter(col("id").eq(occurrence))
        .delete()
        .await?;
    assert!(OccurrenceMember::query().get().await?.is_empty());
    Ok(())
}
