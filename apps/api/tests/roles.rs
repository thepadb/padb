//! Admins changing other accounts' roles with `POST /contributors/{username}/role`, and Moderators and Admins reading
//! who last changed one with `GET /contributors/{username}/moderation`. See ADR 0013 and ADR 0014

mod common;

use axum::http::StatusCode;
use common::review::{
    ADMIN, EDITOR, MODERATOR, NEWCOMER, TRUSTED, accept_as, alton_towers, cast, id_of, live_park,
    pending_update, set_role,
};
use common::tokens::token;
use common::{add_contributor, get_json_as, internal_router, post_json_as};
use serde_json::{Value, json};
use sqlx::PgPool;

/// A second Admin, as nobody may change their own role.
const OTHER_ADMIN: &str = "admin_2";

/// The review cast, with a second Admin.
async fn cast_with_admins(db: &PgPool) {
    cast(db).await;
    let id = add_contributor(db, OTHER_ADMIN, OTHER_ADMIN).await;
    set_role(db, id, "admin").await;
}

/// What `user`, or no one, sending `body` to `username`'s role route is answered with.
async fn send_role_as(
    db: &PgPool,
    user: Option<&str>,
    username: &str,
    body: &Value,
) -> (StatusCode, Value) {
    let token = user.map(token);
    post_json_as(
        internal_router(db.clone()),
        &format!("/contributors/{username}/role"),
        token.as_deref(),
        body,
    )
    .await
}

/// `user` giving `username` the role `role`.
async fn set_role_as(db: &PgPool, user: &str, username: &str, role: &str) -> (StatusCode, Value) {
    send_role_as(db, Some(user), username, &json!({ "role": role })).await
}

/// `username`'s role, `role_changed_at` and `role_changed_by`'s username, as stored.
async fn role_of(db: &PgPool, username: &str) -> (String, Option<String>, Option<String>) {
    sqlx::query_as(
        "SELECT c.role::text, c.role_changed_at::text, b.username
         FROM contributor c LEFT JOIN contributor b ON b.id = c.role_changed_by
         WHERE c.username = $1",
    )
    .bind(username)
    .fetch_one(db)
    .await
    .unwrap()
}

/// What `GET /contributors/{username}/moderation` answers `user`.
async fn moderation_as(db: &PgPool, user: &str, username: &str) -> (StatusCode, Value) {
    get_json_as(
        internal_router(db.clone()),
        &format!("/contributors/{username}/moderation"),
        Some(&token(user)),
    )
    .await
}

#[sqlx::test]
async fn an_admin_changes_anyones_role_recording_who_and_when(db: PgPool) {
    cast_with_admins(&db).await;
    for (target, role) in [
        (EDITOR, "trusted_contributor"),
        (TRUSTED, "moderator"),
        (MODERATOR, "admin"),
        (OTHER_ADMIN, "contributor"),
    ] {
        let (status, body) = set_role_as(&db, ADMIN, target, role).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{target} to {role}: {body}");
        let (now, changed_at, changed_by) = role_of(&db, target).await;
        assert_eq!(now, role, "{target}");
        assert!(changed_at.is_some(), "{target}");
        assert_eq!(changed_by.as_deref(), Some(ADMIN), "{target}");
    }
    // Usernames are unique ignoring case, so any case finds them
    let (status, body) = set_role_as(&db, ADMIN, "Editor", "contributor").await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(role_of(&db, EDITOR).await.0, "contributor");
}

#[sqlx::test]
async fn only_an_admin_changes_roles(db: PgPool) {
    cast_with_admins(&db).await;
    for user in [NEWCOMER, EDITOR, TRUSTED, MODERATOR] {
        let (status, body) = set_role_as(&db, user, NEWCOMER, "moderator").await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{user}: {body}");
        assert_eq!(body["code"], "not_allowed", "{user}");
    }
    let (status, _) = send_role_as(&db, None, NEWCOMER, &json!({ "role": "moderator" })).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        role_of(&db, NEWCOMER).await,
        ("contributor".to_owned(), None, None)
    );
}

#[sqlx::test]
async fn nobody_changes_their_own_role(db: PgPool) {
    cast_with_admins(&db).await;
    // In any case
    let (status, body) = set_role_as(&db, ADMIN, &ADMIN.to_uppercase(), "contributor").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["code"], "cannot_target_self");
    assert_eq!(role_of(&db, ADMIN).await, ("admin".to_owned(), None, None));
}

/// As for every write. See ADR 0013
#[sqlx::test]
async fn a_banned_admin_changes_no_role(db: PgPool) {
    cast_with_admins(&db).await;
    sqlx::query(
        "UPDATE contributor SET banned_at = now(), banned_by = '00000000-0000-7000-8000-000000000001'
         WHERE username = $1",
    )
    .bind(ADMIN)
    .execute(&db)
    .await
    .unwrap();
    let (status, body) = set_role_as(&db, ADMIN, EDITOR, "moderator").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["code"], "banned");
}

#[sqlx::test]
async fn an_unknown_role_is_a_json_bad_request(db: PgPool) {
    cast_with_admins(&db).await;
    for body in [
        json!({ "role": "overlord" }),
        json!({ "role": "Moderator" }),
        json!({ "role": null }),
        json!({}),
    ] {
        let (status, answer) = send_role_as(&db, Some(ADMIN), EDITOR, &body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}: {answer}");
        assert!(answer["error"].is_string(), "{body}: {answer}");
    }
    assert_eq!(
        role_of(&db, EDITOR).await,
        ("contributor".to_owned(), None, None)
    );
}

#[sqlx::test]
async fn an_unknown_username_is_not_found(db: PgPool) {
    cast_with_admins(&db).await;
    // The system Contributor is no one's account, so isn't found
    for username in ["nobody_here", "system"] {
        let (status, body) = set_role_as(&db, ADMIN, username, "moderator").await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{username}: {body}");
    }
}

#[sqlx::test]
async fn setting_the_role_they_have_changes_nothing(db: PgPool) {
    cast_with_admins(&db).await;
    set_role_as(&db, OTHER_ADMIN, TRUSTED, "moderator").await;
    sqlx::query("UPDATE contributor SET role_changed_at = '2026-01-01' WHERE username = $1")
        .bind(TRUSTED)
        .execute(&db)
        .await
        .unwrap();
    let first = role_of(&db, TRUSTED).await;

    let (status, body) = set_role_as(&db, ADMIN, TRUSTED, "moderator").await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(role_of(&db, TRUSTED).await, first);
    assert_eq!(first.2.as_deref(), Some(OTHER_ADMIN));

    // Nor for one whose role was never changed
    let (status, body) = set_role_as(&db, ADMIN, EDITOR, "contributor").await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(
        role_of(&db, EDITOR).await,
        ("contributor".to_owned(), None, None)
    );
}

/// Roles are looked up on every request, so a new one needs no new sign-in. See ADR 0013
#[sqlx::test]
async fn a_new_role_takes_effect_on_the_next_request(db: PgPool) {
    cast_with_admins(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let revision = pending_update(&db, park, json!({ "country": "IE" })).await;
    let (status, body) = accept_as(&db, EDITOR, revision).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");

    set_role_as(&db, ADMIN, EDITOR, "moderator").await;
    let (status, body) = accept_as(&db, EDITOR, revision).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    set_role_as(&db, ADMIN, EDITOR, "contributor").await;
    let (status, body) = moderation_as(&db, EDITOR, NEWCOMER).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["code"], "not_allowed");
}

#[sqlx::test]
async fn moderation_says_who_last_changed_a_role_and_when(db: PgPool) {
    cast_with_admins(&db).await;
    let (status, body) = moderation_as(&db, MODERATOR, EDITOR).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["role_changed_at"], Value::Null);
    assert_eq!(body["role_changed_by"], Value::Null);

    set_role_as(&db, ADMIN, EDITOR, "trusted_contributor").await;
    sqlx::query(
        "UPDATE contributor SET role_changed_at = '2026-01-02T03:04:05Z' WHERE username = $1",
    )
    .bind(EDITOR)
    .execute(&db)
    .await
    .unwrap();
    for user in [MODERATOR, ADMIN] {
        let (status, body) = moderation_as(&db, user, "EDITOR").await;
        assert_eq!(status, StatusCode::OK, "{user}: {body}");
        assert_eq!(body["role_changed_at"], "2026-01-02T03:04:05Z", "{user}");
        assert_eq!(body["role_changed_by"], ADMIN, "{user}");
    }
}

/// Whether the caller may change their role, so the website offers the select only when the API allows it.
#[sqlx::test]
async fn moderation_says_whether_you_may_change_their_role(db: PgPool) {
    cast_with_admins(&db).await;
    for (user, target, may) in [
        (MODERATOR, EDITOR, false),
        (MODERATOR, MODERATOR, false),
        (ADMIN, EDITOR, true),
        (ADMIN, MODERATOR, true),
        (ADMIN, OTHER_ADMIN, true),
        (ADMIN, ADMIN, false),
    ] {
        let (status, body) = moderation_as(&db, user, target).await;
        assert_eq!(status, StatusCode::OK, "{user} reads {target}: {body}");
        assert_eq!(body["can_change_role"], may, "{user} reads {target}");
    }
}

/// The public router has none of it. See ADR 0014
#[sqlx::test]
async fn the_public_router_changes_no_role(db: PgPool) {
    cast_with_admins(&db).await;
    let (status, _) = post_json_as(
        padb_api::public_router(db.clone()),
        &format!("/contributors/{EDITOR}/role"),
        Some(&token(ADMIN)),
        &json!({ "role": "admin" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        role_of(&db, EDITOR).await,
        ("contributor".to_owned(), None, None)
    );
}
