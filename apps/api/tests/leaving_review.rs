//! Leaving review: passing on an Accept once Accepted exceeds Rejected by the threshold. See ADR 0013

mod common;

use axum::Router;
use axum::http::StatusCode;
use common::tokens::token;
use common::{
    add_contributor, add_contributor_in_review, get_json, internal_router,
    internal_router_with_threshold, patch_json_as, post_json_as,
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
        sqlx::query("UPDATE contributor SET role = $2::text::role WHERE id = $1")
            .bind(id)
            .bind(role)
            .execute(db)
            .await
            .unwrap();
    }
}

async fn contributor_id(db: &PgPool, username: &str) -> Uuid {
    sqlx::query_scalar("SELECT id FROM contributor WHERE username = $1")
        .bind(username)
        .fetch_one(db)
        .await
        .unwrap()
}

fn id_of(body: &Value) -> Uuid {
    Uuid::parse_str(body["id"].as_str().unwrap()).unwrap()
}

/// A live Park made by the editor, returning its ID.
async fn live_park(db: &PgPool) -> Uuid {
    let (status, body) = post_json_as(
        internal_router(db.clone()),
        "/parks",
        Some(&token(EDITOR)),
        &json!({ "name_history": [{ "name": "Alton Towers" }], "country": "GB" }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    id_of(&body)
}

/// Saves a change of `park`'s country as the newcomer, answering the save's status: `202` when Pending, `200` when live.
async fn newcomer_saves(router: &Router, park: Uuid, country: &str) -> (StatusCode, Value) {
    patch_json_as(
        router.clone(),
        &format!("/parks/{park}"),
        Some(&token(NEWCOMER)),
        &json!({ "country": country }),
    )
    .await
}

/// `count` Pending updates of `park` by the newcomer, oldest first.
async fn pending_updates(router: &Router, park: Uuid, count: usize) -> Vec<Uuid> {
    let mut made = Vec::new();
    for country in ["IE", "FR", "DE", "ES", "IT", "PT", "NL", "BE"]
        .iter()
        .take(count)
    {
        let (status, body) = newcomer_saves(router, park, country).await;
        assert_eq!(status, StatusCode::ACCEPTED, "{body}");
        made.push(id_of(&body));
    }
    made
}

/// Whether the newcomer is in review: whether their next save, of a country the Park hasn't, is Pending.
async fn newcomer_in_review(db: &PgPool, router: &Router, park: Uuid) -> bool {
    let (_, current) = get_json(
        padb_api::public_router(db.clone()),
        &format!("/v1/parks/{park}"),
    )
    .await;
    let country = if current["country"] == "AT" {
        "CH"
    } else {
        "AT"
    };
    let (status, body) = newcomer_saves(router, park, country).await;
    match status {
        StatusCode::ACCEPTED => true,
        StatusCode::OK => false,
        _ => panic!("the newcomer's save answered {status}: {body}"),
    }
}

async fn accept(router: &Router, revision: Uuid) {
    let (status, body) = post_json_as(
        router.clone(),
        &format!("/revisions/{revision}/accept"),
        Some(&token(MODERATOR)),
        &json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

/// Rejects the Pending `revision` as `user`, or Withdraws it as its own Contributor.
async fn reject_as(router: &Router, user: &str, revision: Uuid) {
    let (status, body) = post_json_as(
        router.clone(),
        &format!("/revisions/{revision}/reject"),
        Some(&token(user)),
        &json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

/// Rejects the Accepted `revision` as `by` would; the API Rejects only Pending Revisions so far.
async fn reject_accepted(db: &PgPool, revision: Uuid, by: Uuid) {
    sqlx::query(
        "UPDATE revision SET rejected_by = $2, rejected_at = clock_timestamp() WHERE id = $1",
    )
    .bind(revision)
    .bind(by)
    .execute(db)
    .await
    .unwrap();
}

async fn state_of(db: &PgPool, revision: Uuid) -> String {
    sqlx::query_scalar("SELECT state FROM revision WHERE id = $1")
        .bind(revision)
        .fetch_one(db)
        .await
        .unwrap()
}

#[sqlx::test]
async fn a_contributor_passes_review_on_the_accept_that_reaches_the_threshold(db: PgPool) {
    cast(&db).await;
    let park = live_park(&db).await;
    let router = internal_router_with_threshold(db.clone(), 3);
    let made = pending_updates(&router, park, 3).await;

    accept(&router, made[0]).await;
    accept(&router, made[1]).await;
    assert!(newcomer_in_review(&db, &router, park).await);

    accept(&router, made[2]).await;
    assert!(!newcomer_in_review(&db, &router, park).await);
}

#[sqlx::test]
async fn rejections_by_others_cancel_accepts(db: PgPool) {
    cast(&db).await;
    let park = live_park(&db).await;
    let moderator = contributor_id(&db, MODERATOR).await;
    let router = internal_router_with_threshold(db.clone(), 1);
    let made = pending_updates(&router, park, 5).await;
    // One Rejected while Pending, and one Accepted then Rejected, which no longer counts as Accepted
    reject_as(&router, MODERATOR, made[0]).await;
    accept(&router, made[1]).await;
    reject_accepted(&db, made[1], moderator).await;

    // 2 Accepted, less 2 Rejected
    accept(&router, made[2]).await;
    accept(&router, made[3]).await;
    assert!(newcomer_in_review(&db, &router, park).await);

    accept(&router, made[4]).await;
    assert!(!newcomer_in_review(&db, &router, park).await);
}

#[sqlx::test]
async fn withdrawn_revisions_count_for_neither_side(db: PgPool) {
    cast(&db).await;
    let park = live_park(&db).await;
    let router = internal_router_with_threshold(db.clone(), 2);
    let made = pending_updates(&router, park, 4).await;
    reject_as(&router, NEWCOMER, made[0]).await;
    reject_as(&router, NEWCOMER, made[1]).await;

    accept(&router, made[2]).await;
    assert!(newcomer_in_review(&db, &router, park).await);

    accept(&router, made[3]).await;
    assert!(!newcomer_in_review(&db, &router, park).await);
}

#[sqlx::test]
async fn revisions_pending_when_a_contributor_passes_stay_pending(db: PgPool) {
    cast(&db).await;
    let park = live_park(&db).await;
    let router = internal_router_with_threshold(db.clone(), 1);
    let made = pending_updates(&router, park, 2).await;

    accept(&router, made[0]).await;

    assert_eq!(state_of(&db, made[1]).await, "pending");
    let (status, body) = newcomer_saves(&router, park, "AT").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(state_of(&db, made[1]).await, "pending");
}

#[sqlx::test]
async fn a_later_rejection_does_not_return_a_contributor_to_review(db: PgPool) {
    cast(&db).await;
    let park = live_park(&db).await;
    let moderator = contributor_id(&db, MODERATOR).await;
    let router = internal_router_with_threshold(db.clone(), 1);
    let made = pending_updates(&router, park, 2).await;
    accept(&router, made[0]).await;

    reject_accepted(&db, made[0], moderator).await;
    reject_as(&router, MODERATOR, made[1]).await;

    assert!(!newcomer_in_review(&db, &router, park).await);
}

#[sqlx::test]
async fn changing_the_threshold_changes_no_one_s_standing(db: PgPool) {
    cast(&db).await;
    let park = live_park(&db).await;
    let made = pending_updates(&internal_router_with_threshold(db.clone(), 5), park, 3).await;
    let at_five = internal_router_with_threshold(db.clone(), 5);
    accept(&at_five, made[0]).await;
    accept(&at_five, made[1]).await;

    // Lowered below their count, they stay in review until their next Accept
    let at_one = internal_router_with_threshold(db.clone(), 1);
    assert!(newcomer_in_review(&db, &at_one, park).await);
    accept(&at_one, made[2]).await;
    assert!(!newcomer_in_review(&db, &at_one, park).await);

    // Raised past their count, they stay passed
    let at_ten = internal_router_with_threshold(db.clone(), 10);
    assert!(!newcomer_in_review(&db, &at_ten, park).await);
}

#[sqlx::test]
async fn the_threshold_defaults_to_ten(db: PgPool) {
    cast(&db).await;
    let park = live_park(&db).await;
    let router = internal_router(db.clone());
    let made = pending_updates(&router, park, 8).await;
    let more = {
        let mut more = made;
        for country in ["LU", "CH"] {
            let (status, body) = newcomer_saves(&router, park, country).await;
            assert_eq!(status, StatusCode::ACCEPTED, "{body}");
            more.push(id_of(&body));
        }
        more
    };
    for revision in &more[..9] {
        accept(&router, *revision).await;
    }
    assert!(newcomer_in_review(&db, &router, park).await);

    accept(&router, more[9]).await;
    assert!(!newcomer_in_review(&db, &router, park).await);
}
