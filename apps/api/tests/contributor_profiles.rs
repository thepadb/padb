//! Contributors' public profiles, from the public `GET /v1/contributors/{username}` and
//! `GET /v1/contributors/{username}/revisions`: anyone may read who a Contributor is and every Revision of theirs on a
//! public record, newest first. See ADR 0012, ADR 0013 and ADR 0014

mod common;

use axum::http::StatusCode;
use common::get_json;
use common::review::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// `path` under `/v1/contributors/`, from the public router.
async fn public(db: &PgPool, path: &str) -> (StatusCode, Value) {
    get_json(
        padb_api::public_router(db.clone()),
        &format!("/v1/contributors/{path}"),
    )
    .await
}

async fn profile(db: &PgPool, username: &str) -> (StatusCode, Value) {
    public(db, username).await
}

/// `username`'s Revisions, with `query` after the path.
async fn revisions(db: &PgPool, username: &str, query: &str) -> (StatusCode, Value) {
    public(db, &format!("{username}/revisions{query}")).await
}

/// Deletes `user`'s account, as the website does, returning the username it's anonymised to: `deleted-` and the end
/// of its Contributor's ID, the random part of a UUIDv7. See ADR 0008
async fn delete_account(db: &PgPool, user: &str) -> String {
    let id: Uuid = sqlx::query_scalar("SELECT id FROM contributor WHERE auth_user_id = $1")
        .bind(user)
        .fetch_one(db)
        .await
        .unwrap();
    let (status, body) = common::delete_as(
        common::internal_router(db.clone()),
        "/contributors/me",
        Some(&common::tokens::token(user)),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    format!("deleted-{}", &id.simple().to_string()[20..])
}

#[sqlx::test]
async fn a_profile_gives_the_username_when_they_joined_and_their_role(db: PgPool) {
    cast(&db).await;

    let (status, body) = profile(&db, MODERATOR).await;

    assert_eq!(status, StatusCode::OK, "{body}");
    let keys: Vec<&String> = body.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["created_at", "role", "username"], "{body}");
    assert_eq!(body["username"], MODERATOR);
    assert_eq!(body["role"], "moderator");
    let joined = body["created_at"].as_str().unwrap();
    assert!(
        joined.len() == 20 && joined.ends_with('Z'),
        "not UTC to the second: {joined}"
    );
}

#[sqlx::test]
async fn a_username_is_found_in_any_case_and_answered_as_chosen(db: PgPool) {
    cast(&db).await;
    let (status, body) = profile(&db, &TRUSTED.to_uppercase()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["username"], TRUSTED);
}

#[sqlx::test]
async fn an_unknown_username_is_not_found_on_both_routes(db: PgPool) {
    cast(&db).await;
    for (status, body) in [
        profile(&db, "nobody").await,
        revisions(&db, "nobody", "").await,
    ] {
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
        assert!(body["error"].is_string(), "{body}");
    }
}

/// Ban state is for Moderators and Admins only, never public.
#[sqlx::test]
async fn never_says_whether_the_account_is_banned(db: PgPool) {
    cast(&db).await;
    let (_, before) = profile(&db, EDITOR).await;
    let (_, before_revisions) = revisions(&db, EDITOR, "").await;
    padb_api::admin::run(&db, &common::args(&["ban", EDITOR]))
        .await
        .unwrap();

    let (status, after) = profile(&db, EDITOR).await;

    assert_eq!(status, StatusCode::OK, "{after}");
    assert_eq!(after, before);
    assert_eq!(revisions(&db, EDITOR, "").await.1, before_revisions);
}

#[sqlx::test]
async fn the_system_contributors_profile_answers_like_any_other(db: PgPool) {
    let (status, body) = profile(&db, "system").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["username"], "system");
    assert_eq!(body["role"], "contributor");
    let (status, page) = revisions(&db, "system", "").await;
    assert_eq!(status, StatusCode::OK, "{page}");
}

#[sqlx::test]
async fn a_deleted_account_answers_under_its_anonymised_username_with_its_revisions(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);

    let anonymised = delete_account(&db, EDITOR).await;

    assert_eq!(profile(&db, EDITOR).await.0, StatusCode::NOT_FOUND);
    assert_eq!(revisions(&db, EDITOR, "").await.0, StatusCode::NOT_FOUND);
    let (status, body) = profile(&db, &anonymised).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["username"], anonymised.as_str());
    let (status, page) = revisions(&db, &anonymised, "").await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(ids(&page).len(), 1, "{page}");
    assert_eq!(page["revisions"][0]["record"]["id"], park.to_string());
    assert_eq!(page["revisions"][0]["author"], anonymised.as_str());
}

#[sqlx::test]
async fn lists_their_revisions_newest_first_across_records_in_the_shared_shape(db: PgPool) {
    cast(&db).await;
    let alton = id_of(&live_park(&db, alton_towers()).await);
    let (status, thorpe) = create_as(
        &db,
        TRUSTED,
        json!({ "name_history": [{ "name": "Thorpe Park" }], "country": "GB" }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{thorpe}");
    let thorpe = id_of(&thorpe);
    let (status, body) = update_as(&db, TRUSTED, alton, json!({ "country": "IE" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // Someone else's Revisions aren't theirs
    update_as(&db, EDITOR, thorpe, json!({ "country": "FR" })).await;

    let (status, page) = revisions(&db, TRUSTED, "").await;

    assert_eq!(status, StatusCode::OK, "{page}");
    let records: Vec<&Value> = page["revisions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|revision| &revision["record"])
        .collect();
    assert_eq!(
        records,
        [
            &json!({ "type": "park", "id": alton, "name": "Alton Towers" }),
            &json!({ "type": "park", "id": thorpe, "name": "Thorpe Park" }),
        ]
    );
    // The same Revision reads the same as in its Park's history
    let (_, history) = get_json(
        padb_api::public_router(db.clone()),
        &format!("/v1/parks/{alton}/revisions"),
    )
    .await;
    assert_eq!(page["revisions"][0], history["revisions"][0]);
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
    let (_, all) = revisions(&db, EDITOR, "").await;
    let all = ids(&all);
    assert_eq!(all.len(), 3);

    let (status, first) = revisions(&db, EDITOR, "?limit=2").await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(ids(&first), all[..2]);
    let next = first["next"].as_str().unwrap();
    update_as(&db, EDITOR, park, json!({ "country": "DE" })).await;
    let (_, second) = revisions(&db, EDITOR, &format!("?limit=2&after={next}")).await;
    assert_eq!(ids(&second), all[2..]);
    assert_eq!(second["next"], Value::Null);
}

/// Pending and Rejected Revisions of public records are listed, as in their record's history; a record that was never
/// public, such as a Pending creation, is not, so nothing unreviewed is shown. See ADR 0013
#[sqlx::test]
async fn lists_revisions_of_public_records_only(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let pending = pending_update(&db, park, json!({ "country": "IE" })).await;
    let withdrawn = pending_update(&db, park, json!({ "country": "FR" })).await;
    let (status, body) = reject_as(&db, NEWCOMER, withdrawn, json!({})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, body) = create_as(
        &db,
        NEWCOMER,
        json!({ "name_history": [{ "name": "Spam Land" }], "country": "GB" }),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");

    let (status, page) = revisions(&db, NEWCOMER, "").await;

    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(ids(&page), [withdrawn, pending]);
    assert_eq!(page["revisions"][0]["withdrawn"], true);
    assert_eq!(page["revisions"][1]["state"], "pending");
    assert!(!page.to_string().contains("Spam Land"), "{page}");
}

/// An Admin Delete erases its Revisions' content, so they show only who erased them, when, and the Delete's public
/// reason. See ADR 0003
#[sqlx::test]
async fn erased_revisions_show_nothing_erased(db: PgPool) {
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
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

    let (status, page) = revisions(&db, EDITOR, "").await;

    assert_eq!(status, StatusCode::OK, "{page}");
    let erased = &page["revisions"][0];
    assert_eq!(erased["erased_by"], ADMIN, "{erased}");
    assert_eq!(erased["rejected_reason"], "Legal takedown");
    assert_eq!(erased["record"]["name"], Value::Null);
    assert!(!page.to_string().contains("Alton Towers"), "{page}");
}

#[sqlx::test]
async fn refuses_what_it_cannot_read_as_json(db: PgPool) {
    cast(&db).await;
    for query in ["?limit=0", "?limit=101", "?limit=ten", "?after=nope"] {
        let (status, body) = revisions(&db, EDITOR, query).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}: {body}");
        assert!(body["error"].is_string(), "{body}");
    }
}

/// Reads are public, so they're on the public router only. See ADR 0014
#[sqlx::test]
async fn is_not_on_the_internal_router(db: PgPool) {
    cast(&db).await;
    for path in [
        format!("/v1/contributors/{EDITOR}"),
        format!("/v1/contributors/{EDITOR}/revisions"),
        format!("/contributors/{EDITOR}"),
        format!("/contributors/{EDITOR}/revisions"),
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
