//! Onboarding: a signed-in person creates their Contributor by choosing a username and accepting the terms. See ADR 0013

mod common;

use axum::http::StatusCode;
use common::tokens::{TERMS_VERSION, Token, token};
use common::{get_json_as, internal_router, post_json_as};
use serde_json::{Value, json};
use sqlx::PgPool;

fn onboarding(username: &str) -> Value {
    json!({ "username": username, "terms_version": TERMS_VERSION })
}

async fn onboard(db: &PgPool, user: &str, body: &Value) -> (StatusCode, Value) {
    post_json_as(
        internal_router(db.clone()),
        "/contributors",
        Some(&token(user)),
        body,
    )
    .await
}

async fn me(db: &PgPool, user: &str) -> (StatusCode, Value) {
    get_json_as(
        internal_router(db.clone()),
        "/contributors/me",
        Some(&token(user)),
    )
    .await
}

#[sqlx::test]
async fn onboarding_creates_the_callers_contributor(db: PgPool) {
    let (status, created) = onboard(&db, "user-1", &onboarding("alice")).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["username"], "alice");
    assert_eq!(created["terms_version"], TERMS_VERSION);

    let (status, found) = me(&db, "user-1").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(found, created);

    let stored: (Option<String>, bool, Option<String>) = sqlx::query_as(
        "SELECT auth_user_id, terms_accepted_at IS NOT NULL, terms_version FROM contributor WHERE username = 'alice'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(
        stored,
        (
            Some("user-1".to_owned()),
            true,
            Some(TERMS_VERSION.to_owned())
        )
    );
}

#[sqlx::test]
async fn me_is_not_found_before_onboarding(db: PgPool) {
    onboard(&db, "user-1", &onboarding("alice")).await;
    let (status, body) = me(&db, "user-2").await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}

#[sqlx::test]
async fn a_second_contributor_for_the_same_person_is_refused(db: PgPool) {
    onboard(&db, "user-1", &onboarding("alice")).await;
    let (status, body) = onboard(&db, "user-1", &onboarding("alice2")).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    let (_, found) = me(&db, "user-1").await;
    assert_eq!(found["username"], "alice");
}

#[sqlx::test]
async fn broken_usernames_are_refused(db: PgPool) {
    for (username, why) in [
        ("ab", "too short"),
        (&"a".repeat(31), "too long"),
        ("ali ce", "a space"),
        ("alicé", "an accent"),
        ("ali.ce", "a full stop"),
        ("", "empty"),
    ] {
        let (status, body) = onboard(&db, "user-1", &onboarding(username)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{why}: {body}");
        assert_eq!(body["field"], "username", "{why}");
    }
    let (status, _) = me(&db, "user-1").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn usernames_at_the_edges_of_the_rules_are_accepted(db: PgPool) {
    for (user, username) in [
        ("user-1", "abc".to_owned()),
        ("user-2", "a".repeat(30)),
        ("user-3", "a_b-c_0-9".to_owned()),
        ("user-4", "deleted".to_owned()),
    ] {
        let (status, body) = onboard(&db, user, &onboarding(&username)).await;
        assert_eq!(status, StatusCode::CREATED, "{username}: {body}");
    }
}

#[sqlx::test]
async fn reserved_usernames_are_refused(db: PgPool) {
    for username in [
        "system",
        "admin",
        "moderator",
        "padb",
        "PADB",
        "deleted-",
        "deleted-alice",
        "Deleted-Alice",
    ] {
        let (status, body) = onboard(&db, "user-1", &onboarding(username)).await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{username}: {body}"
        );
        assert_eq!(body["field"], "username", "{username}");
    }
}

#[sqlx::test]
async fn a_taken_username_is_refused(db: PgPool) {
    onboard(&db, "user-1", &onboarding("alice")).await;
    let (status, body) = onboard(&db, "user-2", &onboarding("alice")).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["field"], "username");
}

#[sqlx::test]
async fn a_username_taken_in_another_case_is_refused(db: PgPool) {
    onboard(&db, "user-1", &onboarding("JustCarty")).await;
    let (status, body) = onboard(&db, "user-2", &onboarding("justcarty")).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["field"], "username");
}

#[sqlx::test]
async fn a_username_keeps_the_case_typed(db: PgPool) {
    let (status, body) = onboard(&db, "user-1", &onboarding("JustCarty")).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["username"], "JustCarty");
}

#[sqlx::test]
async fn terms_that_are_not_current_are_refused(db: PgPool) {
    for version in ["2020-01-01", ""] {
        let body = json!({ "username": "alice", "terms_version": version });
        let (status, body) = onboard(&db, "user-1", &body).await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{version}: {body}"
        );
        assert_eq!(body["field"], "terms_version");
    }
    let (status, _) = me(&db, "user-1").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// Both routes, each answering `token` with the status it gives.
async fn statuses_for(db: &PgPool, token: Option<&str>) -> [StatusCode; 2] {
    let (created, _) = post_json_as(
        internal_router(db.clone()),
        "/contributors",
        token,
        &onboarding("alice"),
    )
    .await;
    let (found, _) = get_json_as(internal_router(db.clone()), "/contributors/me", token).await;
    [created, found]
}

#[sqlx::test]
async fn requests_without_a_token_are_refused(db: PgPool) {
    assert_eq!(statuses_for(&db, None).await, [StatusCode::UNAUTHORIZED; 2]);
}

#[sqlx::test]
async fn bad_tokens_are_refused(db: PgPool) {
    let valid = Token::for_user("user-1");
    for (why, token) in [
        (
            "expired",
            Token {
                expires_in: -120,
                ..Token::for_user("user-1")
            }
            .sign(),
        ),
        (
            "wrongly signed",
            Token {
                other_key: true,
                ..Token::for_user("user-1")
            }
            .sign(),
        ),
        (
            "wrong issuer",
            Token {
                issuer: "http://elsewhere.test",
                ..Token::for_user("user-1")
            }
            .sign(),
        ),
        (
            "wrong audience",
            Token {
                audience: "http://website.test",
                ..Token::for_user("user-1")
            }
            .sign(),
        ),
        ("not a token", "not-a-token".to_owned()),
    ] {
        assert_eq!(
            statuses_for(&db, Some(&token)).await,
            [StatusCode::UNAUTHORIZED; 2],
            "{why}"
        );
    }
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM contributor WHERE auth_user_id IS NOT NULL")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(count, 0);
    assert_eq!(
        statuses_for(&db, Some(&valid.sign())).await,
        [StatusCode::CREATED, StatusCode::OK]
    );
}

#[sqlx::test]
async fn a_contributor_who_never_accepted_terms_can_finish_onboarding(db: PgPool) {
    // Made before onboarding existed, so with no terms accepted
    let id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO contributor (auth_user_id, username) VALUES ('user-1', 'old_name') RETURNING id",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let (status, _) = me(&db, "user-1").await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, created) = onboard(&db, "user-1", &onboarding("alice")).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["id"], id.to_string());
    assert_eq!(created["username"], "alice");
    let (status, found) = me(&db, "user-1").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(found, created);
}
