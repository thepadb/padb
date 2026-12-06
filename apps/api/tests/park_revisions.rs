//! A Park's Revision history, from the public `GET /v1/parks/{id}/revisions`: anyone may read who saved each
//! Revision, when, and what review made of it, newest first. See ADR 0012 and ADR 0014

mod common;

use axum::http::StatusCode;
use common::get_json;
use common::review::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// The Park `park`'s history, with `query` after the path, from the public router.
async fn history(db: &PgPool, park: impl std::fmt::Display, query: &str) -> (StatusCode, Value) {
    get_json(
        padb_api::public_router(db.clone()),
        &format!("/v1/parks/{park}/revisions{query}"),
    )
    .await
}

/// The `(author, state)` of each Revision on a page, in order.
fn listed(page: &Value) -> Vec<(String, String)> {
    page["revisions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|revision| {
            (
                revision["author"].as_str().unwrap().to_owned(),
                revision["state"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[sqlx::test]
async fn lists_a_parks_revisions_newest_first_pending_ones_too(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let (status, body) = update_as(&db, TRUSTED, park, json!({ "country": "IE" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let pending = pending_update(&db, park, json!({ "country": "FR" })).await;
    // Another Park's Revisions aren't its
    live_park(&db, alton_towers()).await;

    let (status, page) = history(&db, park, "").await;

    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(
        listed(&page),
        [
            (NEWCOMER.to_owned(), "pending".to_owned()),
            (TRUSTED.to_owned(), "accepted".to_owned()),
            (EDITOR.to_owned(), "accepted".to_owned()),
        ]
    );
    let newest = &page["revisions"][0];
    assert_eq!(newest["id"], pending.to_string());
    assert_eq!(
        newest["record"],
        json!({ "type": "park", "id": park, "name": "Alton Towers" })
    );
    assert!(newest["created_at"].is_string(), "{newest}");
    assert_eq!(newest["withdrawn"], false);
    assert_eq!(newest["rejected_reason"], Value::Null);
    assert_eq!(newest["superseded_fields"], json!([]));
    assert_eq!(newest["erased_at"], Value::Null);
    assert_eq!(newest["erased_by"], Value::Null);
    assert_eq!(page["next"], Value::Null);
}

#[sqlx::test]
async fn pages_by_cursor_and_stays_the_same_while_revisions_land(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    for country in ["IE", "FR"] {
        let (status, body) = update_as(&db, EDITOR, park, json!({ "country": country })).await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    let (_, all) = history(&db, park, "").await;
    let all = ids(&all);

    let (status, first) = history(&db, park, "?limit=2").await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(ids(&first), all[..2]);
    let next = first["next"].as_str().unwrap();
    // A new Revision lands between the pages
    update_as(&db, EDITOR, park, json!({ "country": "DE" })).await;
    let (_, second) = history(&db, park, &format!("?limit=2&after={next}")).await;
    assert_eq!(ids(&second), all[2..]);
    assert_eq!(second["next"], Value::Null);
}

#[sqlx::test]
async fn withdrawn_only_when_its_author_rejected_it_while_pending(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let withdrawn = pending_update(&db, park, json!({ "country": "IE" })).await;
    let (status, body) = reject_as(&db, NEWCOMER, withdrawn, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rejected = pending_update(&db, park, json!({ "country": "FR" })).await;
    let (status, body) = reject_as(&db, TRUSTED, rejected, json!({ "reason": "Unsourced" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // Accepted, then Rejected by its own author: not a Withdrawal
    let (status, body) = update_as(&db, TRUSTED, park, json!({ "country": "DE" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let own = id_of(&revisions_of(&db, TRUSTED).await[0]);
    let (status, body) = reject_as(&db, TRUSTED, own, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (_, page) = history(&db, park, "").await;

    let by_id = |id: Uuid| {
        page["revisions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|revision| id_of(revision) == id)
            .unwrap()
            .clone()
    };
    assert_eq!(by_id(withdrawn)["state"], "rejected");
    assert_eq!(by_id(withdrawn)["withdrawn"], true);
    assert_eq!(by_id(rejected)["state"], "rejected");
    assert_eq!(by_id(rejected)["withdrawn"], false);
    assert_eq!(by_id(rejected)["rejected_reason"], "Unsourced");
    assert_eq!(by_id(own)["state"], "rejected");
    assert_eq!(by_id(own)["withdrawn"], false);
}

/// Pending Revisions Rejected with their record's Removal weren't Withdrawn, even when their author Removed it.
/// See ADR 0012
#[sqlx::test]
async fn not_withdrawn_when_rejected_with_its_record(db: PgPool) {
    cast(&db).await;
    let (status, park) = create_as(&db, MODERATOR, alton_towers()).await;
    assert_eq!(status, StatusCode::CREATED, "{park}");
    let park = id_of(&park);
    let creation = id_of(&revisions_of(&db, MODERATOR).await[0]);
    // Back in review, so their next save is Pending
    sqlx::query("UPDATE contributor SET review_passed_at = NULL WHERE username = $1")
        .bind(MODERATOR)
        .execute(&db)
        .await
        .unwrap();
    let (status, body) = update_as(&db, MODERATOR, park, json!({ "country": "IE" })).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    let (status, body) = reject_as(&db, MODERATOR, creation, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (_, page) = history(&db, park, "").await;

    assert_eq!(
        listed(&page),
        [
            (MODERATOR.to_owned(), "rejected".to_owned()),
            (MODERATOR.to_owned(), "rejected".to_owned()),
        ]
    );
    assert_eq!(page["revisions"][0]["withdrawn"], false, "{page}");
}

#[sqlx::test]
async fn shows_fields_superseded_on_accepting(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let pending = pending_update(&db, park, json!({ "country": "IE" })).await;
    let (status, body) = update_as(&db, EDITOR, park, json!({ "country": "FR" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = accept_as(&db, MODERATOR, pending).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (_, page) = history(&db, park, "").await;

    let accepted = &page["revisions"][1];
    assert_eq!(id_of(accepted), pending);
    assert_eq!(accepted["state"], "accepted");
    assert_eq!(accepted["superseded_fields"], json!(["country"]));
}

#[sqlx::test]
async fn a_removed_parks_history_still_answers(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let creation = id_of(&revisions_of(&db, EDITOR).await[0]);
    let (status, body) =
        reject_as(&db, MODERATOR, creation, json!({ "reason": "Not a Park" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(public_park(&db, park).await.0, StatusCode::GONE);

    let (status, page) = history(&db, park, "").await;

    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(listed(&page), [(EDITOR.to_owned(), "rejected".to_owned())]);
    assert_eq!(page["revisions"][0]["rejected_reason"], "Not a Park");
    // Named from its creation, as the Park has no row
    assert_eq!(page["revisions"][0]["record"]["name"], "Alton Towers");
}

/// An Admin Delete erases its Revisions' content, so the history shows only who erased each and when, and the
/// Delete's public reason. See ADR 0003
#[sqlx::test]
async fn a_deleted_parks_history_shows_who_erased_it_and_nothing_erased(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let rejected = pending_update(&db, park, json!({ "country": "FR" })).await;
    let (status, body) =
        reject_as(&db, TRUSTED, rejected, json!({ "reason": "Spammy words" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    pending_update(&db, park, json!({ "country": "DE" })).await;
    padb_api::admin::run(
        &db,
        &common::args(&[
            "delete",
            "park",
            &park.to_string(),
            "--as",
            ADMIN,
            "--reason",
            "Legal takedown",
        ]),
    )
    .await
    .unwrap();

    let (status, page) = history(&db, park, "").await;

    assert_eq!(status, StatusCode::OK, "{page}");
    let revisions = page["revisions"].as_array().unwrap();
    assert_eq!(revisions.len(), 3, "{page}");
    for revision in revisions {
        assert_eq!(revision["erased_by"], ADMIN, "{revision}");
        assert!(revision["erased_at"].is_string(), "{revision}");
        assert_eq!(revision["rejected_reason"], "Legal takedown", "{revision}");
        assert_eq!(revision["record"]["name"], Value::Null, "{revision}");
        assert_eq!(revision["state"], "rejected", "{revision}");
    }
    let text = page.to_string();
    for erased in ["Alton Towers", "Spammy words", "Forbidden Valley"] {
        assert!(!text.contains(erased), "{erased} in {text}");
    }
}

#[sqlx::test]
async fn an_id_never_public_is_not_found(db: PgPool) {
    cast(&db).await;
    let (status, body) = history(&db, Uuid::now_v7(), "").await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert!(body["error"].is_string(), "{body}");
    // A Pending creation's Park doesn't exist until it's Accepted. See ADR 0013
    let (status, body) = create_as(&db, NEWCOMER, alton_towers()).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    let pending: Uuid = sqlx::query_scalar("SELECT record_id FROM revision WHERE id = $1")
        .bind(id_of(&body))
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(history(&db, pending, "").await.0, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn refuses_what_it_cannot_read_as_json(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let (status, body) = history(&db, "not-an-id", "").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(body["error"].is_string(), "{body}");
    for query in ["?limit=0", "?limit=101", "?limit=ten", "?after=nope"] {
        let (status, body) = history(&db, park, query).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}: {body}");
        // Refused the same way as on your own Revisions
        let (_, own) = common::get_json_as(
            common::internal_router(db.clone()),
            &format!("/contributors/me/revisions{query}"),
            Some(&common::tokens::token(EDITOR)),
        )
        .await;
        assert_eq!(body, own, "{query}");
    }
    // The largest limit the docs state
    assert_eq!(history(&db, park, "?limit=100").await.0, StatusCode::OK);
}

/// Reads are public, so it's on the public router only. See ADR 0014
#[sqlx::test]
async fn is_not_on_the_internal_router(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    for path in [
        format!("/v1/parks/{park}/revisions"),
        format!("/parks/{park}/revisions"),
    ] {
        let (status, _) = common::get_json_as(
            common::internal_router(db.clone()),
            &path,
            Some(&common::tokens::token(EDITOR)),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
}
