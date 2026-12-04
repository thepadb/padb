//! The list of recent Accepted Revisions, from `GET /revisions?state=accepted`, where reviewers spot bad edits that went
//! live. See ADR 0012 and ADR 0013

mod common;

use axum::http::StatusCode;
use common::review::*;
use common::tokens::token;
use common::{get_json_as, internal_router, post_json_as};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn recent_as(db: &PgPool, user: &str, query: &str) -> (StatusCode, Value) {
    get_json_as(
        internal_router(db.clone()),
        &format!("/revisions?state=accepted{query}"),
        Some(&token(user)),
    )
    .await
}

fn ids(page: &Value) -> Vec<Uuid> {
    page["revisions"]
        .as_array()
        .unwrap()
        .iter()
        .map(id_of)
        .collect()
}

#[sqlx::test]
async fn lists_accepted_revisions_newest_accepted_first(db: PgPool) {
    cast(&db).await;
    let park = live_park(&db, alton_towers()).await;
    let park_id = id_of(&park);
    // Made first, but Accepted last
    let pending = pending_update(&db, park_id, json!({ "country": "IE" })).await;
    update_as(
        &db,
        EDITOR,
        park_id,
        json!({ "status_history": [{ "status": "operating", "began": "1980-04" }] }),
    )
    .await;
    let (_, editors) = get_json_as(
        internal_router(db.clone()),
        "/contributors/me/revisions",
        Some(&token(EDITOR)),
    )
    .await;
    let creation = id_of(&editors["revisions"][1]);
    let live = id_of(&editors["revisions"][0]);
    let (status, _) = accept_as(&db, MODERATOR, pending).await;
    assert_eq!(status, StatusCode::OK);
    // Neither Pending nor Rejected Revisions are listed
    pending_update(&db, park_id, json!({ "country": "FR" })).await;
    update_as(&db, TRUSTED, park_id, json!({ "country": "DE" })).await;
    let (_, trusteds) = get_json_as(
        internal_router(db.clone()),
        "/contributors/me/revisions",
        Some(&token(TRUSTED)),
    )
    .await;
    let rejected = id_of(&trusteds["revisions"][0]);
    post_json_as(
        internal_router(db.clone()),
        &format!("/revisions/{rejected}/reject"),
        Some(&token(MODERATOR)),
        &json!({}),
    )
    .await;

    let (status, page) = recent_as(&db, TRUSTED, "").await;

    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(ids(&page), [pending, live, creation]);
    assert_eq!(page["next"], Value::Null);
    let accepted = &page["revisions"][0];
    assert_eq!(accepted["state"], "accepted");
    assert!(accepted["accepted_at"].as_str().unwrap().ends_with('Z'));
    assert_eq!(
        accepted["record"],
        json!({ "type": "park", "id": park_id, "name": "Alton Towers" })
    );
    assert_eq!(
        accepted["contributor"],
        json!({ "username": NEWCOMER, "accepted": 1, "rejected": 0, "in_review": true, "has_account": true })
    );
    assert_eq!(
        accepted["changes"],
        json!({ "country": { "from": "GB", "to": "IE" } })
    );
    // Rejecting now would leave the country, changed since by the Trusted Contributor's save; their Rejected save
    // still counts as a change since
    assert_eq!(accepted["kept_fields"], json!(["country"]));
    assert_eq!(accepted["superseded_fields"], json!([]));
    assert_eq!(accepted["current"]["country"], "IE");
    assert_eq!(page["revisions"][1]["kept_fields"], json!([]));
}

#[sqlx::test]
async fn shows_fields_superseded_when_accepted(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let pending = pending_update(&db, park, json!({ "country": "IE", "status_history": [] })).await;
    update_as(&db, EDITOR, park, json!({ "country": "FR" })).await;
    accept_as(&db, MODERATOR, pending).await;

    let (_, page) = recent_as(&db, MODERATOR, "").await;

    let accepted = &page["revisions"][0];
    assert_eq!(id_of(accepted), pending);
    assert_eq!(accepted["superseded_fields"], json!(["country"]));
    // Never applied, so not kept either
    assert_eq!(accepted["kept_fields"], json!([]));
}

#[sqlx::test]
async fn pages_newest_first(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    for country in ["IE", "FR", "DE", "ES"] {
        update_as(&db, EDITOR, park, json!({ "country": country })).await;
    }

    let (_, first) = recent_as(&db, TRUSTED, "&limit=2").await;
    let after = first["next"].as_str().unwrap().to_owned();
    let (_, second) = recent_as(&db, TRUSTED, &format!("&limit=2&after={after}")).await;
    let (_, last) = recent_as(
        &db,
        TRUSTED,
        &format!("&limit=2&after={}", second["next"].as_str().unwrap()),
    )
    .await;

    let (_, all) = recent_as(&db, TRUSTED, "").await;
    let listed: Vec<Uuid> = [ids(&first), ids(&second), ids(&last)].concat();
    assert_eq!(listed, ids(&all));
    assert_eq!(listed.len(), 5);
    assert_eq!(last["next"], Value::Null);
}

#[sqlx::test]
async fn is_for_trusted_contributors_and_above(db: PgPool) {
    cast(&db).await;
    for user in [TRUSTED, MODERATOR, ADMIN] {
        assert_eq!(recent_as(&db, user, "").await.0, StatusCode::OK, "{user}");
    }
    for user in [NEWCOMER, EDITOR] {
        let (status, body) = recent_as(&db, user, "").await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{user}: {body}");
        assert_eq!(body["code"], "not_allowed");
    }
    for query in ["&limit=0", "&after=x"] {
        let (status, body) = recent_as(&db, MODERATOR, query).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}: {body}");
    }
}

#[sqlx::test]
async fn refuses_a_cursor_that_isnt_an_accepted_revision(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let pending = pending_update(&db, park, json!({ "country": "IE" })).await;
    for cursor in [pending, Uuid::now_v7()] {
        let (status, body) = recent_as(&db, MODERATOR, &format!("&after={cursor}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{cursor}: {body}");
    }
}

/// A Contributor with no account, as a deleted one has, can't be Demoted, so the list says so.
#[sqlx::test]
async fn says_whose_contributor_has_no_account(db: PgPool) {
    cast(&db).await;
    live_park(&db, alton_towers()).await;
    sqlx::query("UPDATE contributor SET auth_user_id = NULL WHERE username = $1")
        .bind(EDITOR)
        .execute(&db)
        .await
        .unwrap();

    let (status, page) = recent_as(&db, MODERATOR, "").await;

    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(page["revisions"][0]["contributor"]["has_account"], false);
}
