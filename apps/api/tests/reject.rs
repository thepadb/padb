//! Rejecting Accepted Revisions with `POST /revisions/{id}/reject`: setting their fields back, except those changed
//! since, by Trusted Contributors and above. See ADR 0011 and ADR 0012

mod common;

use std::future::Future;
use std::pin::Pin;

use axum::http::StatusCode;
use common::review::*;
use common::tokens::token;
use common::{feed_entries, get_json_as, internal_router};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// A request to make once the race starts.
type Action = Pin<Box<dyn Future<Output = (StatusCode, Value)> + Send>>;

/// Holds the Revision `revision`'s row while `actions` start, waits until each is waiting on it, then lets them race,
/// answering their statuses in order.
async fn race(db: &PgPool, revision: Uuid, actions: Vec<Action>) -> Vec<StatusCode> {
    let mut holder = db.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM revision WHERE id = $1 FOR UPDATE")
        .bind(revision)
        .execute(&mut *holder)
        .await
        .unwrap();
    let count = actions.len() as i64;
    let handles: Vec<_> = actions.into_iter().map(tokio::spawn).collect();
    loop {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(db)
        .await
        .unwrap();
        if waiting == count {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    holder.commit().await.unwrap();
    let mut statuses = Vec::new();
    for handle in handles {
        statuses.push(handle.await.unwrap().0);
    }
    statuses.sort();
    statuses
}

/// The ID of the newest Revision `user` made.
async fn newest_revision_of(db: &PgPool, user: &str) -> Uuid {
    id_of(&revisions_of(db, user).await[0])
}

/// How many Revisions there are.
async fn revision_count(db: &PgPool) -> usize {
    common::revisions(db).await.len()
}

#[sqlx::test]
async fn rejecting_an_accepted_revision_sets_its_fields_back_and_writes_a_change(db: PgPool) {
    cast(&db).await;
    let before = live_park(&db, alton_towers()).await;
    let park = id_of(&before);
    let area = &before["areas"][0];
    let (status, after) = update_as(
        &db,
        EDITOR,
        park,
        json!({
            "country": "IE",
            "status_history": [
                { "status": "operating", "began": "1980-04" },
                { "status": "closed", "began": "2026" },
            ],
            "name_history": [{ "name": "Alton Towers" }, { "name": "Alton Towers Resort", "first_used": "1996" }],
            "areas": [{ "id": area["id"], "name": "Gloomy Wood" }, { "name": "Mutiny Bay" }],
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{after}");
    let revision = newest_revision_of(&db, EDITOR).await;
    let feed_before = feed_entries(&db).await.len();
    let revisions_before = revision_count(&db).await;

    let (status, body) = reject_as(&db, TRUSTED, revision, json!({ "reason": "Vandalism" })).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body,
        json!({ "id": revision, "state": "rejected", "kept_fields": [] })
    );
    let (_, now) = public_park(&db, park).await;
    assert_eq!(now, before);
    // No new Revision, and one Change Feed entry
    assert_eq!(revision_count(&db).await, revisions_before);
    assert_eq!(feed_entries(&db).await.len(), feed_before + 1);
    let mine = revisions_of(&db, EDITOR).await;
    assert_eq!(mine[0]["state"], "rejected");
    assert_eq!(mine[0]["rejected_reason"], "Vandalism");
    // Accepted, later Rejected: still Accepted as it was (ADR 0012)
    let stored = common::revisions(&db).await;
    let stored = stored.last().unwrap();
    assert!(stored.accepted && stored.rejected, "{stored:?}");
}

#[sqlx::test]
async fn rejecting_an_accepted_revision_leaves_fields_changed_since(db: PgPool) {
    cast(&db).await;
    let before = live_park(&db, alton_towers()).await;
    let park = id_of(&before);
    let area = before["areas"][0]["id"].clone();
    update_as(
        &db,
        EDITOR,
        park,
        json!({
            "country": "IE",
            "status_history": [{ "status": "operating", "began": "1980-04" }],
            "name_history": [{ "name": "Alton Towers Resort" }],
            "areas": [{ "id": area, "name": "Forbidden Valley" }, { "name": "Mutiny Bay" }],
        }),
    )
    .await;
    let revision = newest_revision_of(&db, EDITOR).await;
    // Since: the country changed, and changed back; the Areas gained one more. The histories are as it left them
    update_as(&db, TRUSTED, park, json!({ "country": "FR" })).await;
    update_as(&db, TRUSTED, park, json!({ "country": "IE" })).await;
    let (_, areas_since) = public_park(&db, park).await;
    let mut areas: Vec<Value> = areas_since["areas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|area| json!({ "id": area["id"], "name": area["name"] }))
        .collect();
    areas.push(json!({ "name": "Dark Forest" }));
    update_as(&db, TRUSTED, park, json!({ "areas": areas })).await;
    let (_, since) = public_park(&db, park).await;

    let (status, body) = reject_as(&db, MODERATOR, revision, json!({})).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["kept_fields"], json!(["country", "areas"]));
    let (_, now) = public_park(&db, park).await;
    assert_eq!(now["country"], "IE");
    assert_eq!(now["areas"], since["areas"]);
    assert_eq!(now["status_history"], before["status_history"]);
    assert_eq!(now["name_history"], before["name_history"]);
    assert_eq!(now["name"], "Alton Towers");
}

#[sqlx::test]
async fn fields_superseded_when_accepted_are_not_set_back(db: PgPool) {
    cast(&db).await;
    let before = live_park(&db, alton_towers()).await;
    let park = id_of(&before);
    let revision = pending_update(
        &db,
        park,
        json!({ "country": "IE", "status_history": [{ "status": "operating", "began": "1980-04" }] }),
    )
    .await;
    update_as(&db, EDITOR, park, json!({ "country": "FR" })).await;
    let (_, accepted) = accept_as(&db, MODERATOR, revision).await;
    assert_eq!(accepted["superseded_fields"], json!(["country"]));

    let (status, body) = reject_as(&db, TRUSTED, revision, json!({})).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["kept_fields"], json!([]));
    let (_, now) = public_park(&db, park).await;
    // Never applied, so the editor's country stands
    assert_eq!(now["country"], "FR");
    assert_eq!(now["status_history"], before["status_history"]);
}

#[sqlx::test]
async fn a_revision_whose_every_field_changed_since_is_rejected_changing_nothing(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    update_as(&db, EDITOR, park, json!({ "country": "IE" })).await;
    let revision = newest_revision_of(&db, EDITOR).await;
    update_as(&db, TRUSTED, park, json!({ "country": "FR" })).await;
    let feed_before = feed_entries(&db).await.len();

    let (status, body) = reject_as(&db, TRUSTED, revision, json!({})).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["kept_fields"], json!(["country"]));
    assert_eq!(public_park(&db, park).await.1["country"], "FR");
    assert_eq!(feed_entries(&db).await.len(), feed_before);
}

#[sqlx::test]
async fn only_trusted_contributors_and_above_reject_accepted_revisions_their_own_too(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    update_as(&db, EDITOR, park, json!({ "country": "IE" })).await;
    let editors = newest_revision_of(&db, EDITOR).await;
    let newcomers = pending_update(&db, park, json!({ "status_history": [] })).await;
    accept_as(&db, MODERATOR, newcomers).await;

    // Neither may Reject their own once Accepted, nor anyone else's
    for (user, revision) in [
        (EDITOR, editors),
        (NEWCOMER, newcomers),
        (EDITOR, newcomers),
        (NEWCOMER, editors),
    ] {
        let (status, body) = reject_as(&db, user, revision, json!({})).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{user}: {body}");
        assert_eq!(body["code"], "not_allowed");
    }
    assert_eq!(revisions_of(&db, EDITOR).await[0]["state"], "accepted");

    // A Trusted Contributor may, their own too
    update_as(&db, TRUSTED, park, json!({ "country": "FR" })).await;
    let trusted = newest_revision_of(&db, TRUSTED).await;
    let (status, body) = reject_as(&db, TRUSTED, trusted, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    for (user, revision) in [(MODERATOR, editors), (ADMIN, newcomers)] {
        let (status, body) = reject_as(&db, user, revision, json!({})).await;
        assert_eq!(status, StatusCode::OK, "{user}: {body}");
    }
}

#[sqlx::test]
async fn an_accepted_creation_is_not_rejected_yet(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let creation = newest_revision_of(&db, EDITOR).await;

    let (status, body) = reject_as(&db, MODERATOR, creation, json!({})).await;

    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(public_park(&db, park).await.0, StatusCode::OK);
    assert_eq!(revisions_of(&db, EDITOR).await[0]["state"], "accepted");
}

#[sqlx::test]
async fn concurrent_rejections_of_an_accepted_revision_set_it_back_once(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    update_as(&db, EDITOR, park, json!({ "country": "IE" })).await;
    let revision = newest_revision_of(&db, EDITOR).await;
    let feed_before = feed_entries(&db).await.len();

    let (first, second) = (db.clone(), db.clone());
    let statuses = race(
        &db,
        revision,
        vec![
            Box::pin(async move { reject_as(&first, TRUSTED, revision, json!({})).await }),
            Box::pin(async move { reject_as(&second, MODERATOR, revision, json!({})).await }),
        ],
    )
    .await;

    assert_eq!(statuses, [StatusCode::OK, StatusCode::CONFLICT]);
    assert_eq!(feed_entries(&db).await.len(), feed_before + 1);
    assert_eq!(public_park(&db, park).await.1["country"], "GB");
}

#[sqlx::test]
async fn fields_a_rejection_left_as_they_are_dont_count_as_changed_since(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    update_as(
        &db,
        EDITOR,
        park,
        json!({ "country": "IE", "status_history": [] }),
    )
    .await;
    let revision = newest_revision_of(&db, EDITOR).await;
    update_as(&db, TRUSTED, park, json!({ "country": "FR" })).await;
    let pending = pending_update(&db, park, json!({ "country": "DE" })).await;
    let (_, rejected) = reject_as(&db, MODERATOR, revision, json!({})).await;
    assert_eq!(rejected["kept_fields"], json!(["country"]));

    // The Rejection set the Status History back, but never touched the country, so the Pending change to it applies
    let (status, body) = accept_as(&db, ADMIN, pending).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["superseded_fields"], json!([]));
    assert_eq!(public_park(&db, park).await.1["country"], "DE");
}

/// Withdrawing is Rejecting one's own Pending Revision; Rejecting one's own Accepted one counts against them as any
/// Rejection does. See GLOSSARY.md
#[sqlx::test]
async fn rejecting_ones_own_accepted_revision_is_not_withdrawing_it(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    update_as(&db, TRUSTED, park, json!({ "country": "IE" })).await;
    let rejected = newest_revision_of(&db, TRUSTED).await;
    update_as(&db, TRUSTED, park, json!({ "status_history": [] })).await;

    let (status, body) = reject_as(&db, TRUSTED, rejected, json!({})).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(revisions_of(&db, TRUSTED).await[1]["state"], "rejected");
    let (status, recent) = get_json_as(
        internal_router(db.clone()),
        "/revisions?state=accepted",
        Some(&token(MODERATOR)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{recent}");
    assert_eq!(
        recent["revisions"][0]["contributor"],
        json!({ "username": TRUSTED, "accepted": 1, "rejected": 1, "in_review": false, "has_account": true })
    );
}
