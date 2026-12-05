//! Removed Parks: Rejecting an Accepted creation removes the Park, and its ID then answers `410 Gone`, so consumers can
//! tell a deliberate removal from a broken link. See ADR 0003 and ADR 0012

mod common;

use axum::http::StatusCode;
use common::review::*;
use common::{feed_entries, get_json};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

/// A live Park by the editor, with its histories and an Area, then a live update by the Trusted Contributor; returns
/// the Park's ID, its creation's ID and the update's ID.
async fn edited_park(db: &PgPool) -> (Uuid, Uuid, Uuid) {
    let park = id_of(&live_park(db, alton_towers()).await);
    let creation = id_of(&revisions_of(db, EDITOR).await[0]);
    let (status, body) = update_as(db, TRUSTED, park, json!({ "country": "IE" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let update = id_of(&revisions_of(db, TRUSTED).await[0]);
    (park, creation, update)
}

/// Whether anything is left of the Park `park`: its row, histories or Areas.
async fn anything_left_of(db: &PgPool, park: Uuid) -> bool {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM park WHERE id = $1)
             OR EXISTS (SELECT FROM park_status_history WHERE park_id = $1)
             OR EXISTS (SELECT FROM park_name_history WHERE park_id = $1)
             OR EXISTS (SELECT FROM area WHERE park_id = $1)",
    )
    .bind(park)
    .fetch_one(db)
    .await
    .unwrap()
}

/// Removes a Park by Rejecting its Accepted creation `creation`.
async fn remove(db: &PgPool, creation: Uuid) {
    let (status, body) = reject_as(db, MODERATOR, creation, json!({ "reason": "Spam" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[sqlx::test]
async fn rejecting_an_accepted_creation_removes_the_park_and_writes_a_change(db: PgPool) {
    cast(&db).await;
    let (park, creation, update) = edited_park(&db).await;
    let feed_before = feed_entries(&db).await.len();
    let revisions_before = common::revisions(&db).await.len();

    let (status, body) = reject_as(&db, MODERATOR, creation, json!({})).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body,
        json!({ "id": creation, "state": "rejected", "kept_fields": [] })
    );
    assert!(!anything_left_of(&db, park).await);
    let feed = feed_entries(&db).await;
    assert_eq!(feed.len(), feed_before + 1);
    assert_eq!(feed.last().unwrap(), &("park".to_owned(), park));
    // No new Revision, and the later one stays as it was
    assert_eq!(common::revisions(&db).await.len(), revisions_before);
    assert_eq!(revisions_of(&db, EDITOR).await[0]["state"], "rejected");
    let trusted = revisions_of(&db, TRUSTED).await;
    assert_eq!(id_of(&trusted[0]), update);
    assert_eq!(trusted[0]["state"], "accepted");
}

/// Removing a record is a Moderator's call, so Trusted Contributors may Reject only Accepted edits. See GLOSSARY.md
#[sqlx::test]
async fn only_moderators_and_admins_reject_an_accepted_creation(db: PgPool) {
    cast(&db).await;
    let (park, creation, _) = edited_park(&db).await;

    for user in [TRUSTED, EDITOR, NEWCOMER] {
        let (status, body) = reject_as(&db, user, creation, json!({})).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{user}: {body}");
        assert_eq!(body["code"], "not_allowed");
    }
    assert!(anything_left_of(&db, park).await);
    assert_eq!(revisions_of(&db, EDITOR).await[0]["state"], "accepted");

    let (status, body) = reject_as(&db, ADMIN, creation, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(!anything_left_of(&db, park).await);
}

#[sqlx::test]
async fn a_removed_park_answers_410_with_when_it_was_removed(db: PgPool) {
    cast(&db).await;
    let (park, creation, _) = edited_park(&db).await;
    remove(&db, creation).await;
    let rejected_at: String = sqlx::query_scalar(
        r#"SELECT to_char(rejected_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') FROM revision WHERE id = $1"#,
    )
    .bind(creation)
    .fetch_one(&db)
    .await
    .unwrap();

    let (status, body) = public_park(&db, park).await;

    assert_eq!(status, StatusCode::GONE, "{body}");
    assert_eq!(body["removed_at"], rejected_at);
    assert!(body["error"].is_string(), "{body}");
}

#[sqlx::test]
async fn an_id_never_public_answers_404(db: PgPool) {
    cast(&db).await;
    // A Pending creation, Withdrawn, was never Accepted, so never public
    let (status, pending) = create_as(&db, NEWCOMER, alton_towers()).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{pending}");
    let withdrawn = id_of(&pending);
    let park: Uuid = sqlx::query_scalar("SELECT record_id FROM revision WHERE id = $1")
        .bind(withdrawn)
        .fetch_one(&db)
        .await
        .unwrap();
    let (status, body) = reject_as(&db, NEWCOMER, withdrawn, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    for id in [park, Uuid::now_v7()] {
        let (status, body) = public_park(&db, id).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
        assert!(body.get("removed_at").is_none(), "{body}");
    }
}

#[sqlx::test]
async fn removed_parks_are_not_listed(db: PgPool) {
    cast(&db).await;
    let (_, creation, _) = edited_park(&db).await;
    let kept = id_of(
        &live_park(
            &db,
            json!({ "name_history": [{ "name": "Thorpe Park" }], "country": "GB" }),
        )
        .await,
    );
    remove(&db, creation).await;

    let (status, page) = get_json(padb_api::public_router(db.clone()), "/v1/parks").await;

    assert_eq!(status, StatusCode::OK, "{page}");
    let ids: Vec<Uuid> = page["parks"]
        .as_array()
        .unwrap()
        .iter()
        .map(id_of)
        .collect();
    assert_eq!(ids, [kept]);
}

#[sqlx::test]
async fn a_removed_park_is_not_updated(db: PgPool) {
    cast(&db).await;
    let (park, creation, _) = edited_park(&db).await;
    remove(&db, creation).await;

    for user in [EDITOR, NEWCOMER] {
        let (status, body) = update_as(&db, user, park, json!({ "country": "FR" })).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{user}: {body}");
    }
    assert!(!anything_left_of(&db, park).await);
}

#[sqlx::test]
async fn a_pending_revision_of_a_removed_park_is_not_accepted(db: PgPool) {
    cast(&db).await;
    let (park, creation, _) = edited_park(&db).await;
    let pending = pending_update(&db, park, json!({ "country": "FR" })).await;
    remove(&db, creation).await;

    let (status, body) = accept_as(&db, ADMIN, pending).await;

    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(public_park(&db, park).await.0, StatusCode::GONE);
    assert_eq!(revisions_of(&db, NEWCOMER).await[0]["state"], "rejected");
}

/// Removing a Park Rejects its Pending Revisions with it, by whoever Removed it and with no reason, so none waits in
/// the queue for a Park that's gone. See ADR 0012
#[sqlx::test]
async fn removing_a_park_rejects_its_pending_revisions(db: PgPool) {
    cast(&db).await;
    let (park, creation, _) = edited_park(&db).await;
    let pending = pending_update(&db, park, json!({ "country": "FR" })).await;
    // Another Park's, which stays Pending
    let other = id_of(&live_park(&db, alton_towers()).await);
    let kept = pending_update(&db, other, json!({ "country": "DE" })).await;

    remove(&db, creation).await;

    let rejection = rejection_of(&db, pending).await;
    assert_eq!(rejection.state, "rejected");
    assert_eq!(rejection.rejected_by.as_deref(), Some(MODERATOR));
    assert_eq!(rejection.rejected_reason, None);
    assert!(rejection.rejected_with_record);
    let (status, queue) = queue_as(&db, MODERATOR).await;
    assert_eq!(status, StatusCode::OK, "{queue}");
    assert_eq!(ids(&queue), [kept], "{queue}");
}

/// A Pending Revision Rejected with its Park's Removal is no fault of its Contributor's, so, like a Withdrawal, it
/// neither counts against them nor is listed as Rejected. See ADR 0013
#[sqlx::test]
async fn pending_revisions_rejected_with_a_removal_dont_count_against_their_contributors(
    db: PgPool,
) {
    cast(&db).await;
    let (park, creation, _) = edited_park(&db).await;
    pending_update(&db, park, json!({ "country": "FR" })).await;
    let other = id_of(&live_park(&db, alton_towers()).await);
    pending_update(&db, other, json!({ "country": "DE" })).await;

    remove(&db, creation).await;

    let (_, queue) = queue_as(&db, MODERATOR).await;
    assert_eq!(
        queue["revisions"][0]["contributor"]["username"], NEWCOMER,
        "{queue}"
    );
    assert_eq!(
        queue["revisions"][0]["contributor"]["rejected"], 0,
        "{queue}"
    );
    let (status, rejected) = common::get_json_as(
        common::internal_router(db.clone()),
        "/revisions?state=rejected",
        Some(&common::tokens::token(MODERATOR)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{rejected}");
    assert_eq!(ids(&rejected), [creation], "{rejected}");
}

#[sqlx::test]
async fn a_later_revision_of_a_removed_park_is_not_rejected(db: PgPool) {
    cast(&db).await;
    let (park, creation, update) = edited_park(&db).await;
    remove(&db, creation).await;

    let (status, body) = reject_as(&db, MODERATOR, update, json!({})).await;

    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(!anything_left_of(&db, park).await);
    assert_eq!(revisions_of(&db, TRUSTED).await[0]["state"], "accepted");
}

#[sqlx::test]
async fn a_removed_creation_is_not_rejected_again(db: PgPool) {
    cast(&db).await;
    let (_, creation, _) = edited_park(&db).await;
    remove(&db, creation).await;

    let (status, body) = reject_as(&db, ADMIN, creation, json!({})).await;

    assert_eq!(status, StatusCode::CONFLICT, "{body}");
}

#[test]
fn the_public_spec_describes_the_410() {
    let spec = serde_json::to_value(padb_api::public_openapi()).unwrap();
    let gone = &spec["paths"]["/v1/parks/{id}"]["get"]["responses"]["410"];
    assert_eq!(
        gone["content"]["application/json"]["schema"]["$ref"], "#/components/schemas/RemovedBody",
        "{gone}"
    );
    let body = &spec["components"]["schemas"]["RemovedBody"];
    assert_eq!(body["required"], json!(["error", "removed_at"]), "{body}");
}

/// How many of the test database's connections are waiting on a lock.
async fn waiting_on_locks(db: &PgPool) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'",
    )
    .fetch_one(db)
    .await
    .unwrap()
}

/// Waits until `count` of the test database's connections are waiting on a lock.
async fn until_waiting(db: &PgPool, count: i64) {
    while waiting_on_locks(db).await < count {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

/// A Removal holding the Park's row while an Accept of one of its Pending Revisions holds that Revision would
/// deadlock, so a Removal takes the Revisions first: the Accept then waits, and finds it Rejected.
#[sqlx::test]
async fn an_accept_racing_a_removal_finds_its_revision_rejected(db: PgPool) {
    cast(&db).await;
    let (park, creation, _) = edited_park(&db).await;
    let pending = pending_update(&db, park, json!({ "country": "FR" })).await;
    let mut holder = db.begin().await.unwrap();
    sqlx::query("SELECT FROM park WHERE id = $1 FOR UPDATE")
        .bind(park)
        .execute(&mut *holder)
        .await
        .unwrap();

    // The Removal queues first, then the Accept
    let removing = db.clone();
    let removal =
        tokio::spawn(async move { reject_as(&removing, MODERATOR, creation, json!({})).await });
    until_waiting(&db, 1).await;
    let accepting = db.clone();
    let accept = tokio::spawn(async move { accept_as(&accepting, ADMIN, pending).await });
    until_waiting(&db, 2).await;
    holder.commit().await.unwrap();

    let (removed, removed_body) = removal.await.unwrap();
    let (accepted, accepted_body) = accept.await.unwrap();
    assert_eq!(removed, StatusCode::OK, "{removed_body}");
    assert_eq!(accepted, StatusCode::CONFLICT, "{accepted_body}");
    assert_eq!(revisions_of(&db, NEWCOMER).await[0]["state"], "rejected");
}
