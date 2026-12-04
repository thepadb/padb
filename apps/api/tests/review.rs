//! Reviewing Pending Revisions: the queue from `GET /revisions?state=pending`, and `POST /revisions/{id}/accept`. See
//! ADR 0012 and ADR 0013

mod common;

use axum::http::StatusCode;
use common::tokens::token;
use common::{
    add_contributor, add_contributor_in_review, feed_entries, get_json, get_json_as,
    internal_router, patch_json_as, post_json_as,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// The Better Auth users each test may act as, each with the same username.
const NEWCOMER: &str = "newcomer";
const EDITOR: &str = "editor";
const TRUSTED: &str = "trusted";
const MODERATOR: &str = "moderator_1";
const ADMIN: &str = "admin_1";

/// Makes the Contributors: a newcomer in review, an editor past it, and one of each role above Contributor.
async fn cast(db: &PgPool) {
    add_contributor_in_review(db, NEWCOMER, NEWCOMER).await;
    add_contributor(db, EDITOR, EDITOR).await;
    for (user, role) in [
        (TRUSTED, "trusted_contributor"),
        (MODERATOR, "moderator"),
        (ADMIN, "admin"),
    ] {
        let id = add_contributor(db, user, user).await;
        set_role(db, id, role).await;
    }
}

async fn set_role(db: &PgPool, contributor: Uuid, role: &str) {
    sqlx::query("UPDATE contributor SET role = $2::text::role WHERE id = $1")
        .bind(contributor)
        .bind(role)
        .execute(db)
        .await
        .unwrap();
}

fn id_of(body: &Value) -> Uuid {
    Uuid::parse_str(body["id"].as_str().unwrap()).unwrap()
}

/// Creates a Park as `user`, answering its status and body.
async fn create_as(db: &PgPool, user: &str, park: Value) -> (StatusCode, Value) {
    post_json_as(
        internal_router(db.clone()),
        "/parks",
        Some(&token(user)),
        &park,
    )
    .await
}

/// Updates the Park `park` as `user`, answering its status and body.
async fn update_as(db: &PgPool, user: &str, park: Uuid, body: Value) -> (StatusCode, Value) {
    patch_json_as(
        internal_router(db.clone()),
        &format!("/parks/{park}"),
        Some(&token(user)),
        &body,
    )
    .await
}

/// A live Park made by the editor, returning it as saved.
async fn live_park(db: &PgPool, park: Value) -> Value {
    let (status, body) = create_as(db, EDITOR, park).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body
}

/// A Pending update of `park` by the newcomer, returning the Revision's ID.
async fn pending_update(db: &PgPool, park: Uuid, body: Value) -> Uuid {
    let (status, body) = update_as(db, NEWCOMER, park, body).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    id_of(&body)
}

async fn queue_as(db: &PgPool, user: &str) -> (StatusCode, Value) {
    get_json_as(
        internal_router(db.clone()),
        "/revisions?state=pending",
        Some(&token(user)),
    )
    .await
}

async fn accept_as(db: &PgPool, user: &str, revision: Uuid) -> (StatusCode, Value) {
    post_json_as(
        internal_router(db.clone()),
        &format!("/revisions/{revision}/accept"),
        Some(&token(user)),
        &json!({}),
    )
    .await
}

async fn reject_as(db: &PgPool, user: &str, revision: Uuid, body: Value) -> (StatusCode, Value) {
    post_json_as(
        internal_router(db.clone()),
        &format!("/revisions/{revision}/reject"),
        Some(&token(user)),
        &body,
    )
    .await
}

/// `user`'s own Revisions, newest first, as "Your Revisions" lists them.
async fn revisions_of(db: &PgPool, user: &str) -> Vec<Value> {
    let (status, page) = get_json_as(
        internal_router(db.clone()),
        "/contributors/me/revisions",
        Some(&token(user)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{page}");
    page["revisions"].as_array().unwrap().clone()
}

async fn public_park(db: &PgPool, id: Uuid) -> (StatusCode, Value) {
    get_json(
        padb_api::public_router(db.clone()),
        &format!("/v1/parks/{id}"),
    )
    .await
}

fn alton_towers() -> Value {
    json!({
        "name_history": [{ "name": "Alton Towers" }],
        "country": "GB",
        "status_history": [{ "status": "operating", "began": "1980" }],
        "areas": [{ "name": "Forbidden Valley" }],
    })
}

#[sqlx::test]
async fn the_queue_lists_pending_revisions_oldest_first_with_all_a_reviewer_needs(db: PgPool) {
    cast(&db).await;
    let park = live_park(&db, alton_towers()).await;
    let park_id = id_of(&park);
    let first = pending_update(&db, park_id, json!({ "country": "IE" })).await;
    let (status, created) = create_as(
        &db,
        NEWCOMER,
        json!({ "name_history": [{ "name": "Thorpe Park" }], "country": "GB" }),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{created}");
    let second = id_of(&created);
    // Neither live saves nor anyone's Accepted Revisions are queued
    update_as(&db, EDITOR, park_id, json!({ "country": "FR" })).await;

    let (status, page) = queue_as(&db, MODERATOR).await;

    assert_eq!(status, StatusCode::OK, "{page}");
    let revisions = page["revisions"].as_array().unwrap();
    assert_eq!(revisions.len(), 2, "{page}");
    assert_eq!(page["next"], Value::Null);

    let update = &revisions[0];
    assert_eq!(id_of(update), first);
    assert_eq!(update["state"], "pending");
    assert!(update["created_at"].as_str().unwrap().ends_with('Z'));
    assert_eq!(
        update["record"],
        json!({ "type": "park", "id": park_id, "name": "Alton Towers" })
    );
    assert_eq!(
        update["contributor"],
        json!({ "username": NEWCOMER, "accepted": 0, "rejected": 0, "in_review": true })
    );
    assert_eq!(
        update["changes"],
        json!({ "country": { "from": "GB", "to": "IE" } })
    );
    // The record as it is now, after the editor's later save
    assert_eq!(update["current"]["country"], "FR");
    assert_eq!(update["current"]["areas"], park["areas"]);

    let creation = &revisions[1];
    assert_eq!(id_of(creation), second);
    assert_eq!(creation["record"]["name"], "Thorpe Park");
    assert_eq!(
        creation["changes"]["name"],
        json!({ "from": null, "to": "Thorpe Park" })
    );
    assert_eq!(creation["current"], Value::Null);
}

#[sqlx::test]
async fn the_queue_says_which_fields_accepting_would_skip(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(
        &db,
        park,
        json!({
            "country": "IE",
            "status_history": [{ "status": "operating", "began": "1980-04" }],
            "areas": [{ "name": "Forbidden Valley" }, { "name": "Mutiny Bay" }],
        }),
    )
    .await;
    // Since: the country changed and changed back, and the Status History gained an entry; the Areas are as they were
    update_as(&db, EDITOR, park, json!({ "country": "FR" })).await;
    update_as(&db, EDITOR, park, json!({ "country": "GB" })).await;
    update_as(
        &db,
        EDITOR,
        park,
        json!({
            "status_history": [
                { "status": "operating", "began": "1980" },
                { "status": "closed", "began": "2026" },
            ],
        }),
    )
    .await;

    let (status, page) = queue_as(&db, MODERATOR).await;

    assert_eq!(status, StatusCode::OK, "{page}");
    let queued = &page["revisions"][0];
    assert_eq!(id_of(queued), revision);
    assert_eq!(
        queued["superseded_fields"],
        json!(["country", "status_history"])
    );
    // What it says is what Accepting does
    let (_, accepted) = accept_as(&db, MODERATOR, revision).await;
    assert_eq!(accepted["superseded_fields"], queued["superseded_fields"]);
}

#[sqlx::test]
async fn the_queue_shows_list_changes_entry_by_entry(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let area = live_park_area(&db, park).await;
    pending_update(
        &db,
        park,
        json!({
            "status_history": [
                { "status": "operating", "began": "1980" },
                { "status": "closed", "began": "2026" },
            ],
            "areas": [{ "id": area, "name": "X-Sector" }, { "name": "Mutiny Bay" }],
        }),
    )
    .await;

    let (_, page) = queue_as(&db, TRUSTED).await;

    let changes = &page["revisions"][0]["changes"];
    assert_eq!(
        changes["status_history"],
        json!({ "added": [{ "position": 1, "status": "closed", "began": "2026" }] })
    );
    assert_eq!(
        changes["areas"]["changed"],
        json!([{ "id": area, "name": { "from": "Forbidden Valley", "to": "X-Sector" } }])
    );
    assert_eq!(changes["areas"]["added"][0]["name"], "Mutiny Bay");
}

async fn live_park_area(db: &PgPool, park: Uuid) -> Uuid {
    let (_, body) = public_park(db, park).await;
    id_of(&body["areas"][0])
}

#[sqlx::test]
async fn the_queue_counts_each_contributors_accepted_and_rejected_revisions(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let newcomer: Uuid = sqlx::query_scalar("SELECT id FROM contributor WHERE username = $1")
        .bind(NEWCOMER)
        .fetch_one(&db)
        .await
        .unwrap();
    let moderator: Uuid = sqlx::query_scalar("SELECT id FROM contributor WHERE username = $1")
        .bind(MODERATOR)
        .fetch_one(&db)
        .await
        .unwrap();
    for country in ["IE", "FR", "DE", "ES", "IT"] {
        pending_update(&db, park, json!({ "country": country })).await;
    }
    // Two Accepted, one Accepted then Rejected, one Rejected by a Moderator, and one withdrawn, which counts for neither
    let ids: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM revision WHERE contributor_id = $1 ORDER BY id")
            .bind(newcomer)
            .fetch_all(&db)
            .await
            .unwrap();
    sqlx::query("UPDATE revision SET accepted_by = $2, accepted_at = now() WHERE id = ANY($1)")
        .bind(&ids[0..3])
        .bind(moderator)
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("UPDATE revision SET rejected_by = $2, rejected_at = now() WHERE id = $1")
        .bind(ids[2])
        .bind(moderator)
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("UPDATE revision SET rejected_by = $2, rejected_at = now() WHERE id = $1")
        .bind(ids[3])
        .bind(moderator)
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("UPDATE revision SET rejected_by = $2, rejected_at = now() WHERE id = $1")
        .bind(ids[4])
        .bind(newcomer)
        .execute(&db)
        .await
        .unwrap();
    pending_update(&db, park, json!({ "country": "PT" })).await;

    let (_, page) = queue_as(&db, MODERATOR).await;

    assert_eq!(page["revisions"].as_array().unwrap().len(), 1, "{page}");
    assert_eq!(
        page["revisions"][0]["contributor"],
        json!({ "username": NEWCOMER, "accepted": 2, "rejected": 2, "in_review": true })
    );
}

#[sqlx::test]
async fn the_queue_pages_oldest_first(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let mut made = Vec::new();
    for country in ["IE", "FR", "DE"] {
        made.push(pending_update(&db, park, json!({ "country": country })).await);
    }
    let (status, first) = get_json_as(
        internal_router(db.clone()),
        "/revisions?state=pending&limit=2",
        Some(&token(MODERATOR)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let next = first["next"].as_str().unwrap();
    let (_, second) = get_json_as(
        internal_router(db.clone()),
        &format!("/revisions?state=pending&limit=2&after={next}"),
        Some(&token(MODERATOR)),
    )
    .await;
    let listed: Vec<Uuid> = [&first, &second]
        .iter()
        .flat_map(|page| page["revisions"].as_array().unwrap().iter().map(id_of))
        .collect();
    assert_eq!(listed, made);
    assert_eq!(second["next"], Value::Null);
}

#[sqlx::test]
async fn the_queue_is_for_trusted_contributors_and_above(db: PgPool) {
    cast(&db).await;
    for user in [TRUSTED, MODERATOR, ADMIN] {
        assert_eq!(queue_as(&db, user).await.0, StatusCode::OK, "{user}");
    }
    for user in [NEWCOMER, EDITOR] {
        let (status, body) = queue_as(&db, user).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{user}: {body}");
        assert_eq!(body["code"], "not_allowed");
    }
    let (status, _) = get_json_as(
        internal_router(db.clone()),
        "/revisions?state=pending",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn the_queue_needs_a_state_it_knows(db: PgPool) {
    cast(&db).await;
    for query in [
        "",
        "?state=pending&limit=0",
        "?state=soon",
        "?state=pending&after=x",
    ] {
        let (status, body) = get_json_as(
            internal_router(db.clone()),
            &format!("/revisions{query}"),
            Some(&token(MODERATOR)),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}: {body}");
    }
}

#[sqlx::test]
async fn accepting_applies_the_revision_and_writes_a_change(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let area = live_park_area(&db, park).await;
    let revision = pending_update(
        &db,
        park,
        json!({
            "country": "IE",
            "name_history": [{ "name": "Alton Towers" }, { "name": "Alton Towers Resort", "first_used": "1996" }],
            "status_history": [
                { "status": "operating", "began": "1980" },
                { "status": "refurbishing", "began": "2026-01" },
            ],
            "areas": [{ "id": area, "name": "X-Sector" }, { "name": "Mutiny Bay" }],
        }),
    )
    .await;
    let feed_before = feed_entries(&db).await.len();

    let (status, body) = accept_as(&db, MODERATOR, revision).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body,
        json!({ "id": revision, "state": "accepted", "superseded_fields": [] })
    );
    let (_, read) = public_park(&db, park).await;
    assert_eq!(read["name"], "Alton Towers Resort");
    assert_eq!(read["country"], "IE");
    assert_eq!(read["status_history"][1]["status"], "refurbishing");
    assert_eq!(read["name_history"][1]["first_used"], "1996");
    let areas: Vec<&str> = read["areas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|area| area["name"].as_str().unwrap())
        .collect();
    assert_eq!(areas, ["Mutiny Bay", "X-Sector"]);
    assert_eq!(read["areas"][1]["id"], json!(area));

    let feed = feed_entries(&db).await;
    assert_eq!(feed.len(), feed_before + 1);
    assert_eq!(feed.last().unwrap(), &("park".to_owned(), park));
    let accepted_by: String = sqlx::query_scalar(
        "SELECT c.username FROM revision r JOIN contributor c ON c.id = r.accepted_by
         WHERE r.id = $1 AND r.state = 'accepted'",
    )
    .bind(revision)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(accepted_by, MODERATOR);
    assert_eq!(queue_as(&db, MODERATOR).await.1["revisions"], json!([]));
}

#[sqlx::test]
async fn admins_accept_too(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(&db, park, json!({ "country": "IE" })).await;
    assert_eq!(accept_as(&db, ADMIN, revision).await.0, StatusCode::OK);
    assert_eq!(public_park(&db, park).await.1["country"], "IE");
}

#[sqlx::test]
async fn fields_changed_since_are_superseded_and_left_alone(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(
        &db,
        park,
        json!({
            "country": "IE",
            "name_history": [{ "name": "Alton Towers Resort" }],
            "status_history": [{ "status": "operating", "began": "1980-04" }],
        }),
    )
    .await;
    // Since: the country changed, and the Status History gained an entry; the name is as it was
    update_as(
        &db,
        EDITOR,
        park,
        json!({
            "country": "FR",
            "status_history": [
                { "status": "operating", "began": "1980" },
                { "status": "closed", "began": "2026" },
            ],
        }),
    )
    .await;

    let (status, body) = accept_as(&db, MODERATOR, revision).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["superseded_fields"],
        json!(["country", "status_history"])
    );
    let (_, read) = public_park(&db, park).await;
    assert_eq!(read["country"], "FR");
    assert_eq!(read["status_history"][0]["began"], "1980");
    assert_eq!(read["status_history"].as_array().unwrap().len(), 2);
    assert_eq!(read["name"], "Alton Towers Resort");
    let stored: Vec<String> =
        sqlx::query_scalar("SELECT superseded_fields FROM revision WHERE id = $1")
            .bind(revision)
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(stored, ["country", "status_history"]);
}

#[sqlx::test]
async fn a_list_changed_anywhere_since_is_superseded_whole(db: PgPool) {
    cast(&db).await;
    let park = live_park(
        &db,
        json!({
            "name_history": [{ "name": "Alton Towers" }],
            "country": "GB",
            "status_history": [
                { "status": "operating", "began": "1980" },
                { "status": "refurbishing", "began": "2020" },
            ],
            "areas": [{ "name": "Forbidden Valley" }, { "name": "Gloomy Wood" }],
        }),
    )
    .await;
    let id = id_of(&park);
    let areas = &park["areas"];
    let revision = pending_update(
        &db,
        id,
        json!({
            "status_history": [
                { "status": "operating", "began": "1980-04" },
                { "status": "refurbishing", "began": "2020" },
            ],
            "areas": [{ "id": areas[0]["id"], "name": "X-Sector" }, { "id": areas[1]["id"], "name": "Gloomy Wood" }],
        }),
    )
    .await;
    // Since: other entries of each list changed, leaving the ones the Revision changes as they were
    update_as(
        &db,
        EDITOR,
        id,
        json!({
            "status_history": [
                { "status": "operating", "began": "1980" },
                { "status": "operating", "began": "2021" },
            ],
            "areas": [{ "id": areas[0]["id"], "name": "Forbidden Valley" }, { "id": areas[1]["id"], "name": "Dark Forest" }],
        }),
    )
    .await;

    let (status, body) = accept_as(&db, MODERATOR, revision).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["superseded_fields"],
        json!(["status_history", "areas"])
    );
    let (_, read) = public_park(&db, id).await;
    assert_eq!(read["status_history"][0]["began"], "1980");
    assert_eq!(read["areas"][0]["name"], "Dark Forest");
    assert_eq!(read["areas"][1]["name"], "Forbidden Valley");
}

#[sqlx::test]
async fn a_revision_with_every_field_superseded_is_accepted_changing_nothing(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(&db, park, json!({ "country": "IE" })).await;
    update_as(&db, EDITOR, park, json!({ "country": "FR" })).await;
    let feed_before = feed_entries(&db).await.len();

    let (status, body) = accept_as(&db, MODERATOR, revision).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["superseded_fields"], json!(["country"]));
    assert_eq!(public_park(&db, park).await.1["country"], "FR");
    // Nothing public changed
    assert_eq!(feed_entries(&db).await.len(), feed_before);
}

#[sqlx::test]
async fn accepting_a_pending_creation_makes_the_park_with_its_ids(db: PgPool) {
    cast(&db).await;
    let (status, body) = create_as(&db, NEWCOMER, alton_towers()).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    let revision = id_of(&body);
    let (park, area): (Uuid, String) = sqlx::query_as(
        "SELECT record_id, changes -> 'areas' -> 'added' -> 0 ->> 'id' FROM revision WHERE id = $1",
    )
    .bind(revision)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(public_park(&db, park).await.0, StatusCode::NOT_FOUND);

    let (status, body) = accept_as(&db, MODERATOR, revision).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, read) = public_park(&db, park).await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(
        read,
        json!({
            "id": park,
            "name": "Alton Towers",
            "country": "GB",
            "resort": null,
            "status_history": [{ "status": "operating", "began": "1980" }],
            "name_history": [{ "name": "Alton Towers", "first_used": null }],
            "areas": [{ "id": area, "name": "Forbidden Valley" }],
        })
    );
    assert_eq!(
        feed_entries(&db).await.last().unwrap(),
        &("park".to_owned(), park)
    );
    // Now it exists, it can be edited like any Park
    assert_eq!(
        update_as(&db, EDITOR, park, json!({ "country": "IE" }))
            .await
            .0,
        StatusCode::OK
    );
}

#[sqlx::test]
async fn nobody_accepts_their_own_revision(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    // A Moderator still in review, so their saves are Pending
    let id = add_contributor_in_review(&db, "new_moderator", "new_moderator").await;
    set_role(&db, id, "moderator").await;
    let (status, body) = update_as(&db, "new_moderator", park, json!({ "country": "IE" })).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");

    let (status, refused) = accept_as(&db, "new_moderator", id_of(&body)).await;

    assert_eq!(status, StatusCode::FORBIDDEN, "{refused}");
    assert_eq!(refused["code"], "own_revision");
    assert_eq!(public_park(&db, park).await.1["country"], "GB");
    assert_eq!(
        accept_as(&db, MODERATOR, id_of(&body)).await.0,
        StatusCode::OK
    );
}

#[sqlx::test]
async fn only_moderators_and_admins_accept(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(&db, park, json!({ "country": "IE" })).await;

    for user in [NEWCOMER, EDITOR, TRUSTED] {
        let (status, body) = accept_as(&db, user, revision).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{user}: {body}");
        assert_eq!(body["code"], "not_allowed", "{user}");
    }
    assert_eq!(public_park(&db, park).await.1["country"], "GB");
    let (status, _) = post_json_as(
        internal_router(db.clone()),
        &format!("/revisions/{revision}/accept"),
        None,
        &json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn only_pending_revisions_are_accepted(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(&db, park, json!({ "country": "IE" })).await;
    assert_eq!(accept_as(&db, MODERATOR, revision).await.0, StatusCode::OK);

    let (status, body) = accept_as(&db, ADMIN, revision).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");

    // A live save is Accepted already
    let live: Uuid = sqlx::query_scalar(
        "SELECT r.id FROM revision r JOIN contributor c ON c.id = r.contributor_id WHERE c.username = $1",
    )
    .bind(EDITOR)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(
        accept_as(&db, MODERATOR, live).await.0,
        StatusCode::CONFLICT
    );

    let rejected = pending_update(&db, park, json!({ "country": "FR" })).await;
    sqlx::query(
        "UPDATE revision SET rejected_by = contributor_id, rejected_at = now() WHERE id = $1",
    )
    .bind(rejected)
    .execute(&db)
    .await
    .unwrap();
    assert_eq!(
        accept_as(&db, MODERATOR, rejected).await.0,
        StatusCode::CONFLICT
    );

    let (status, _) = accept_as(&db, MODERATOR, Uuid::now_v7()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn a_revision_of_a_removed_record_is_not_accepted(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(&db, park, json!({ "country": "IE" })).await;
    // Removed as Rejecting its Accepted creation will remove it
    sqlx::query("DELETE FROM park WHERE id = $1")
        .bind(park)
        .execute(&db)
        .await
        .unwrap();

    let (status, body) = accept_as(&db, MODERATOR, revision).await;

    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(public_park(&db, park).await.0, StatusCode::NOT_FOUND);
    let state: String = sqlx::query_scalar("SELECT state FROM revision WHERE id = $1")
        .bind(revision)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(state, "pending");
}

#[sqlx::test]
async fn concurrent_accepts_apply_once(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(
        &db,
        park,
        json!({ "areas": [{ "name": "Forbidden Valley" }, { "name": "Mutiny Bay" }] }),
    )
    .await;
    let feed_before = feed_entries(&db).await.len();

    // Hold the Revision's row so both Accepts start and wait on it, then let them race
    let mut holder = db.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM revision WHERE id = $1 FOR UPDATE")
        .bind(revision)
        .execute(&mut *holder)
        .await
        .unwrap();
    let first = tokio::spawn({
        let db = db.clone();
        async move { accept_as(&db, MODERATOR, revision).await }
    });
    let second = tokio::spawn({
        let db = db.clone();
        async move { accept_as(&db, ADMIN, revision).await }
    });
    loop {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        if waiting == 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    holder.commit().await.unwrap();

    let mut statuses = [first.await.unwrap().0, second.await.unwrap().0];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::CONFLICT]);
    assert_eq!(feed_entries(&db).await.len(), feed_before + 1);
    let areas: i64 = sqlx::query_scalar("SELECT count(*) FROM area WHERE park_id = $1")
        .bind(park)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(areas, 2);
}

#[sqlx::test]
async fn an_accepted_revision_shows_as_accepted_to_its_author_with_superseded_fields(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(
        &db,
        park,
        json!({ "country": "IE", "name_history": [{ "name": "Alton Towers Resort" }] }),
    )
    .await;
    update_as(&db, EDITOR, park, json!({ "country": "FR" })).await;
    accept_as(&db, MODERATOR, revision).await;

    let (status, page) = get_json_as(
        internal_router(db.clone()),
        "/contributors/me/revisions",
        Some(&token(NEWCOMER)),
    )
    .await;

    assert_eq!(status, StatusCode::OK, "{page}");
    let mine = &page["revisions"][0];
    assert_eq!(id_of(mine), revision);
    assert_eq!(mine["state"], "accepted");
    assert_eq!(mine["superseded_fields"], json!(["country"]));
}

#[sqlx::test]
async fn your_contributor_says_your_role(db: PgPool) {
    cast(&db).await;
    for (user, role) in [
        (EDITOR, "contributor"),
        (TRUSTED, "trusted_contributor"),
        (MODERATOR, "moderator"),
        (ADMIN, "admin"),
    ] {
        let (status, me) = get_json_as(
            internal_router(db.clone()),
            "/contributors/me",
            Some(&token(user)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{me}");
        assert_eq!(me["role"], role, "{user}");
    }
}

#[sqlx::test]
async fn a_trusted_contributor_rejects_a_pending_revision_with_a_reason(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(&db, park, json!({ "country": "IE" })).await;
    let feed_before = feed_entries(&db).await.len();

    let (status, body) = reject_as(
        &db,
        TRUSTED,
        revision,
        json!({ "reason": "Alton Towers is in Staffordshire" }),
    )
    .await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({ "id": revision, "state": "rejected" }));
    // Never applied, and nothing public changed
    assert_eq!(public_park(&db, park).await.1["country"], "GB");
    assert_eq!(feed_entries(&db).await.len(), feed_before);
    let theirs = revisions_of(&db, NEWCOMER).await;
    assert_eq!(theirs[0]["state"], "rejected");
    assert_eq!(
        theirs[0]["rejected_reason"],
        "Alton Towers is in Staffordshire"
    );
    // Off the queue, and counted against them
    pending_update(&db, park, json!({ "country": "FR" })).await;
    let (_, page) = queue_as(&db, MODERATOR).await;
    assert_eq!(page["revisions"].as_array().unwrap().len(), 1, "{page}");
    assert_eq!(page["revisions"][0]["contributor"]["rejected"], 1);
}

#[sqlx::test]
async fn a_contributor_withdraws_their_own_pending_revision(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(&db, park, json!({ "country": "IE" })).await;

    let (status, body) = reject_as(&db, NEWCOMER, revision, json!({})).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(public_park(&db, park).await.1["country"], "GB");
    let theirs = revisions_of(&db, NEWCOMER).await;
    assert_eq!(theirs[0]["state"], "rejected");
    assert_eq!(theirs[0]["rejected_reason"], Value::Null);
    // Withdrawing doesn't count against them
    pending_update(&db, park, json!({ "country": "FR" })).await;
    let (_, page) = queue_as(&db, MODERATOR).await;
    assert_eq!(
        page["revisions"][0]["contributor"],
        json!({ "username": NEWCOMER, "accepted": 0, "rejected": 0, "in_review": true })
    );
}

#[sqlx::test]
async fn moderators_and_admins_reject_too(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    for user in [MODERATOR, ADMIN] {
        let revision = pending_update(&db, park, json!({ "country": "IE" })).await;
        let (status, body) = reject_as(&db, user, revision, json!({})).await;
        assert_eq!(status, StatusCode::OK, "{user}: {body}");
    }
    assert_eq!(public_park(&db, park).await.1["country"], "GB");
}

#[sqlx::test]
async fn only_trusted_contributors_and_above_reject_others_revisions(db: PgPool) {
    cast(&db).await;
    add_contributor_in_review(&db, "another_newcomer", "another_newcomer").await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(&db, park, json!({ "country": "IE" })).await;

    for user in [EDITOR, "another_newcomer"] {
        let (status, body) = reject_as(&db, user, revision, json!({ "reason": "No" })).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{user}: {body}");
        assert_eq!(body["code"], "not_allowed", "{user}");
    }
    let (status, _) = post_json_as(
        internal_router(db.clone()),
        &format!("/revisions/{revision}/reject"),
        None,
        &json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let theirs = revisions_of(&db, NEWCOMER).await;
    assert_eq!(theirs[0]["state"], "pending");
    assert_eq!(theirs[0]["rejected_reason"], Value::Null);
}

#[sqlx::test]
async fn only_pending_revisions_are_rejected_here(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(&db, park, json!({ "country": "IE" })).await;
    let (status, _) = reject_as(&db, TRUSTED, revision, json!({ "reason": "First" })).await;
    assert_eq!(status, StatusCode::OK);

    let (status, body) = reject_as(&db, MODERATOR, revision, json!({ "reason": "Second" })).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(
        revisions_of(&db, NEWCOMER).await[0]["rejected_reason"],
        "First"
    );
    // Nor withdrawn once Rejected
    assert_eq!(
        reject_as(&db, NEWCOMER, revision, json!({})).await.0,
        StatusCode::CONFLICT
    );

    // Rejecting an Accepted Revision isn't here yet (#89), so it's refused, and left as it is
    let accepted = pending_update(&db, park, json!({ "country": "FR" })).await;
    assert_eq!(accept_as(&db, MODERATOR, accepted).await.0, StatusCode::OK);
    assert_eq!(
        reject_as(&db, ADMIN, accepted, json!({})).await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(public_park(&db, park).await.1["country"], "FR");

    let (status, _) = reject_as(&db, ADMIN, Uuid::now_v7(), json!({})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn a_concurrent_accept_and_reject_settle_one_way(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(&db, park, json!({ "country": "IE" })).await;

    // Hold the Revision's row so both start and wait on it, then let them race
    let mut holder = db.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM revision WHERE id = $1 FOR UPDATE")
        .bind(revision)
        .execute(&mut *holder)
        .await
        .unwrap();
    let accept = tokio::spawn({
        let db = db.clone();
        async move { accept_as(&db, MODERATOR, revision).await.0 }
    });
    let reject = tokio::spawn({
        let db = db.clone();
        async move { reject_as(&db, TRUSTED, revision, json!({})).await.0 }
    });
    loop {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        if waiting == 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    holder.commit().await.unwrap();

    let (accepted, rejected) = (accept.await.unwrap(), reject.await.unwrap());
    let state = &revisions_of(&db, NEWCOMER).await[0]["state"];
    let country = &public_park(&db, park).await.1["country"];
    if accepted == StatusCode::OK {
        assert_eq!(rejected, StatusCode::CONFLICT);
        assert_eq!(
            (state.as_str(), country.as_str()),
            (Some("accepted"), Some("IE"))
        );
    } else {
        assert_eq!((accepted, rejected), (StatusCode::CONFLICT, StatusCode::OK));
        assert_eq!(
            (state.as_str(), country.as_str()),
            (Some("rejected"), Some("GB"))
        );
    }
}

#[sqlx::test]
async fn a_blank_reason_is_no_reason(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(&db, park, json!({ "country": "IE" })).await;

    let (status, body) = reject_as(&db, TRUSTED, revision, json!({ "reason": "  " })).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        revisions_of(&db, NEWCOMER).await[0]["rejected_reason"],
        Value::Null
    );
}

#[sqlx::test]
async fn a_reason_is_at_most_500_characters(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(&db, park, json!({ "country": "IE" })).await;

    let (status, body) =
        reject_as(&db, TRUSTED, revision, json!({ "reason": "é".repeat(501) })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["field"], "reason");
    assert_eq!(revisions_of(&db, NEWCOMER).await[0]["state"], "pending");

    let (status, body) =
        reject_as(&db, TRUSTED, revision, json!({ "reason": "é".repeat(500) })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}
