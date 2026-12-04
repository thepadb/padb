//! The list of recent Rejected Revisions, from `GET /revisions?state=rejected`, where reviewers see each other's
//! Rejections and why. Withdrawals aren't listed. See ADR 0003, ADR 0012 and ADR 0013

mod common;

use axum::http::StatusCode;
use common::review::*;
use common::tokens::token;
use common::{delete_as, get_json_as, internal_router};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn rejected_as(db: &PgPool, user: &str, query: &str) -> (StatusCode, Value) {
    get_json_as(
        internal_router(db.clone()),
        &format!("/revisions?state=rejected{query}"),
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

async fn rejected(db: &PgPool, user: &str, revision: Uuid, reason: Value) {
    let (status, body) = reject_as(db, user, revision, json!({ "reason": reason })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[sqlx::test]
async fn lists_rejected_revisions_newest_rejected_first(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    // Made first, but Rejected last
    let first_made = pending_update(&db, park, json!({ "country": "IE" })).await;
    let pending = pending_update(&db, park, json!({ "country": "FR" })).await;
    rejected(&db, TRUSTED, pending, json!("Alton Towers is in England.")).await;
    // Accepted, then Rejected
    update_as(&db, EDITOR, park, json!({ "country": "DE" })).await;
    let accepted = id_of(&revisions_of(&db, EDITOR).await[0]);
    rejected(&db, MODERATOR, accepted, Value::Null).await;
    rejected(&db, TRUSTED, first_made, json!("Not Ireland")).await;
    // Neither Pending nor Accepted Revisions are listed
    pending_update(&db, park, json!({ "country": "ES" })).await;

    let (status, page) = rejected_as(&db, TRUSTED, "").await;

    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(ids(&page), [first_made, accepted, pending]);
    assert_eq!(page["next"], Value::Null);
    let pending = &page["revisions"][2];
    assert_eq!(pending["state"], "rejected");
    assert!(pending["rejected_at"].as_str().unwrap().ends_with('Z'));
    assert_eq!(pending["rejected_reason"], "Alton Towers is in England.");
    assert_eq!(pending["rejected_by"], TRUSTED);
    assert_eq!(pending["accepted_at"], Value::Null);
    assert_eq!(pending["erased_at"], Value::Null);
    assert_eq!(
        pending["record"],
        json!({ "type": "park", "id": park, "name": "Alton Towers" })
    );
    assert_eq!(
        pending["contributor"],
        json!({ "username": NEWCOMER, "accepted": 0, "rejected": 2, "in_review": true, "has_account": true })
    );
    assert_eq!(
        pending["changes"],
        json!({ "country": { "from": "GB", "to": "FR" } })
    );
    assert_eq!(pending["current"]["country"], "GB");
    let accepted = &page["revisions"][1];
    assert_eq!(accepted["rejected_by"], MODERATOR);
    assert_eq!(accepted["rejected_reason"], Value::Null);
    assert!(accepted["accepted_at"].as_str().unwrap().ends_with('Z'));
}

#[sqlx::test]
async fn shows_fields_kept_when_rejected(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    update_as(&db, EDITOR, park, json!({ "country": "IE" })).await;
    let accepted = id_of(&revisions_of(&db, EDITOR).await[0]);
    update_as(&db, TRUSTED, park, json!({ "country": "FR" })).await;
    rejected(&db, MODERATOR, accepted, Value::Null).await;

    let (_, page) = rejected_as(&db, MODERATOR, "").await;

    assert_eq!(id_of(&page["revisions"][0]), accepted);
    assert_eq!(page["revisions"][0]["kept_fields"], json!(["country"]));
}

#[sqlx::test]
async fn leaves_out_withdrawals(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let withdrawn = pending_update(&db, park, json!({ "country": "IE" })).await;
    rejected(&db, NEWCOMER, withdrawn, Value::Null).await;
    // Their own Accepted Revision, Rejected by them, isn't a Withdrawal
    update_as(&db, TRUSTED, park, json!({ "country": "FR" })).await;
    let own = id_of(&revisions_of(&db, TRUSTED).await[0]);
    rejected(&db, TRUSTED, own, Value::Null).await;

    let (status, page) = rejected_as(&db, MODERATOR, "").await;

    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(ids(&page), [own]);
}

#[sqlx::test]
async fn pages_newest_first(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let mut made = Vec::new();
    for country in ["IE", "FR", "DE", "ES", "IT"] {
        made.push(pending_update(&db, park, json!({ "country": country })).await);
    }
    for revision in &made {
        rejected(&db, TRUSTED, *revision, Value::Null).await;
    }

    let (_, first) = rejected_as(&db, TRUSTED, "&limit=2").await;
    let (_, second) = rejected_as(
        &db,
        TRUSTED,
        &format!("&limit=2&after={}", first["next"].as_str().unwrap()),
    )
    .await;
    let (_, last) = rejected_as(
        &db,
        TRUSTED,
        &format!("&limit=2&after={}", second["next"].as_str().unwrap()),
    )
    .await;

    let listed: Vec<Uuid> = [ids(&first), ids(&second), ids(&last)].concat();
    made.reverse();
    assert_eq!(listed, made);
    assert_eq!(last["next"], Value::Null);
}

/// An Admin Delete erases every Revision of the Park, and Rejects its creation with a public reason, which each of
/// its Rejected Revisions shows in place of its own, erased with the rest. See ADR 0003
#[sqlx::test]
async fn lists_erased_revisions_with_the_deletes_reason(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let creation = id_of(&revisions_of(&db, EDITOR).await[0]);
    let earlier = pending_update(&db, park, json!({ "country": "IE" })).await;
    rejected(&db, TRUSTED, earlier, json!("Spam")).await;
    padb_api::admin::run(
        &db,
        &common::args(&[
            "delete",
            "park",
            &park.to_string(),
            "--as",
            ADMIN,
            "--reason",
            "Copyright",
        ]),
    )
    .await
    .unwrap();

    let (status, page) = rejected_as(&db, MODERATOR, "").await;

    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(ids(&page), [creation, earlier]);
    for revision in page["revisions"].as_array().unwrap() {
        assert!(
            revision["erased_at"].as_str().unwrap().ends_with('Z'),
            "{revision}"
        );
        assert_eq!(revision["changes"], json!({}), "{revision}");
        assert_eq!(revision["rejected_reason"], "Copyright", "{revision}");
        assert_eq!(revision["current"], Value::Null, "{revision}");
    }
    assert_eq!(page["revisions"][0]["rejected_by"], ADMIN);
    assert_eq!(page["revisions"][1]["rejected_by"], TRUSTED);
}

/// Who Rejected it is named as `ContributorStanding` names a Contributor, a deleted one by its `deleted-` username.
#[sqlx::test]
async fn names_a_deleted_rejecter_as_deleted(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(&db, park, json!({ "country": "IE" })).await;
    rejected(&db, TRUSTED, revision, Value::Null).await;
    let (status, body) = delete_as(
        internal_router(db.clone()),
        "/contributors/me",
        Some(&token(TRUSTED)),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");

    let (_, page) = rejected_as(&db, MODERATOR, "").await;

    let by = page["revisions"][0]["rejected_by"].as_str().unwrap();
    assert!(by.starts_with("deleted-"), "{by}");
}

#[sqlx::test]
async fn is_for_trusted_contributors_and_above(db: PgPool) {
    cast(&db).await;
    for user in [TRUSTED, MODERATOR, ADMIN] {
        assert_eq!(rejected_as(&db, user, "").await.0, StatusCode::OK, "{user}");
    }
    for user in [NEWCOMER, EDITOR] {
        let (status, body) = rejected_as(&db, user, "").await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{user}: {body}");
        assert_eq!(body["code"], "not_allowed");
    }
    let (status, body) = rejected_as(&db, "no-username", "").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["code"], "no_contributor");
    for query in ["&limit=0", "&after=x"] {
        let (status, body) = rejected_as(&db, MODERATOR, query).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}: {body}");
    }
}

#[sqlx::test]
async fn refuses_a_cursor_that_isnt_a_listed_rejected_revision(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let pending = pending_update(&db, park, json!({ "country": "IE" })).await;
    // Rejected, but Withdrawn, so never listed
    let withdrawn = pending_update(&db, park, json!({ "country": "FR" })).await;
    rejected(&db, NEWCOMER, withdrawn, Value::Null).await;
    for cursor in [pending, withdrawn, Uuid::now_v7()] {
        let (status, body) = rejected_as(&db, MODERATOR, &format!("&after={cursor}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{cursor}: {body}");
    }
}

#[sqlx::test]
async fn names_every_state_when_refusing_another(db: PgPool) {
    cast(&db).await;
    let (status, body) = get_json_as(
        internal_router(db.clone()),
        "/revisions?state=withdrawn",
        Some(&token(MODERATOR)),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("pending, accepted or rejected"),
        "{body}"
    );
}
