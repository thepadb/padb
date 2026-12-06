//! Moderators and Admins banning and unbanning accounts with `POST /contributors/{username}/ban` and `/unban`, and
//! reading who banned them with `GET /contributors/{username}/moderation`. See ADR 0013 and ADR 0014

mod common;

use axum::http::StatusCode;
use common::tokens::token;
use common::{add_contributor, get_json, get_json_as, internal_router, post_json_as};
use serde_json::{Value, json};
use sqlx::PgPool;

/// The Better Auth users each test may act as, each with the same username.
const EDITOR: &str = "editor";
const TRUSTED: &str = "trusted";
const MODERATOR: &str = "moderator_1";
const OTHER_MODERATOR: &str = "moderator_2";
const ADMIN: &str = "admin_1";
const OTHER_ADMIN: &str = "admin_2";

/// Makes a Contributor past review for each role, two of Moderator and Admin.
async fn cast(db: &PgPool) {
    for (user, role) in [
        (EDITOR, "contributor"),
        (TRUSTED, "trusted_contributor"),
        (MODERATOR, "moderator"),
        (OTHER_MODERATOR, "moderator"),
        (ADMIN, "admin"),
        (OTHER_ADMIN, "admin"),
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

/// A POST to `uri` as `user`, or with no token.
async fn post_as(db: &PgPool, user: Option<&str>, uri: &str) -> (StatusCode, Value) {
    let token = user.map(token);
    post_json_as(
        internal_router(db.clone()),
        uri,
        token.as_deref(),
        &json!({}),
    )
    .await
}

/// `user` banning or unbanning `username`, as `action` says.
async fn moderate(db: &PgPool, user: &str, action: &str, username: &str) -> (StatusCode, Value) {
    post_as(
        db,
        Some(user),
        &format!("/contributors/{username}/{action}"),
    )
    .await
}

/// What `GET /contributors/{username}/moderation` answers `user`.
async fn moderation_as(db: &PgPool, user: Option<&str>, username: &str) -> (StatusCode, Value) {
    let token = user.map(token);
    get_json_as(
        internal_router(db.clone()),
        &format!("/contributors/{username}/moderation"),
        token.as_deref(),
    )
    .await
}

/// `username`'s `banned_at` and `banned_by`, as stored.
async fn ban_of(db: &PgPool, username: &str) -> (Option<String>, Option<String>) {
    sqlx::query_as(
        "SELECT c.banned_at::text, b.username
         FROM contributor c LEFT JOIN contributor b ON b.id = c.banned_by
         WHERE c.username = $1",
    )
    .bind(username)
    .fetch_one(db)
    .await
    .unwrap()
}

/// What `user` creating a Park is answered with.
async fn create_park_as(db: &PgPool, user: &str) -> (StatusCode, Value) {
    post_json_as(
        internal_router(db.clone()),
        "/parks",
        Some(&token(user)),
        &json!({ "name_history": [{ "name": "Alton Towers" }], "country": "GB" }),
    )
    .await
}

#[sqlx::test]
async fn a_moderators_ban_refuses_the_next_save_until_unbanned(db: PgPool) {
    cast(&db).await;
    assert_eq!(create_park_as(&db, EDITOR).await.0, StatusCode::CREATED);

    // Usernames are unique ignoring case, so any case finds them
    let (status, body) = moderate(&db, MODERATOR, "ban", "Editor").await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(ban_of(&db, EDITOR).await.1.as_deref(), Some(MODERATOR));
    let (status, body) = create_park_as(&db, EDITOR).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "banned");

    let (status, body) = moderate(&db, MODERATOR, "unban", EDITOR).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(ban_of(&db, EDITOR).await, (None, None));
    assert_eq!(create_park_as(&db, EDITOR).await.0, StatusCode::CREATED);
}

#[sqlx::test]
async fn a_moderator_bans_only_contributors_and_trusted_contributors(db: PgPool) {
    cast(&db).await;
    for target in [EDITOR, TRUSTED] {
        for action in ["ban", "unban"] {
            let (status, body) = moderate(&db, MODERATOR, action, target).await;
            assert_eq!(status, StatusCode::NO_CONTENT, "{action} {target}: {body}");
        }
    }
    for target in [OTHER_MODERATOR, ADMIN] {
        for action in ["ban", "unban"] {
            let (status, body) = moderate(&db, MODERATOR, action, target).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{action} {target}: {body}");
            assert_eq!(body["code"], "cannot_target_role", "{action} {target}");
        }
        assert_eq!(ban_of(&db, target).await, (None, None));
    }
}

#[sqlx::test]
async fn an_admin_bans_anyone_but_themselves(db: PgPool) {
    cast(&db).await;
    for target in [EDITOR, TRUSTED, MODERATOR, OTHER_ADMIN] {
        let (status, body) = moderate(&db, ADMIN, "ban", target).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "ban {target}: {body}");
        assert_eq!(ban_of(&db, target).await.1.as_deref(), Some(ADMIN));
        let (status, body) = moderate(&db, ADMIN, "unban", target).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "unban {target}: {body}");
    }
}

#[sqlx::test]
async fn nobody_bans_or_unbans_themselves(db: PgPool) {
    cast(&db).await;
    for user in [MODERATOR, ADMIN] {
        for action in ["ban", "unban"] {
            // In any case
            let (status, body) = moderate(&db, user, action, &user.to_uppercase()).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{user} {action}: {body}");
            assert_eq!(body["code"], "cannot_target_self", "{user} {action}");
        }
        assert_eq!(ban_of(&db, user).await, (None, None));
    }
}

#[sqlx::test]
async fn only_moderators_and_admins_ban_or_unban(db: PgPool) {
    cast(&db).await;
    for action in ["ban", "unban"] {
        let uri = format!("/contributors/{EDITOR}/{action}");
        for user in [EDITOR, TRUSTED] {
            let (status, body) = post_as(&db, Some(user), &uri).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{action} as {user}: {body}");
            assert_eq!(body["code"], "not_allowed", "{action} as {user}");
        }
        let (status, _) = post_as(&db, None, &uri).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{action}");
    }
    assert_eq!(ban_of(&db, EDITOR).await, (None, None));
}

/// As for every write. See ADR 0013
#[sqlx::test]
async fn a_banned_moderator_or_admin_bans_no_one(db: PgPool) {
    cast(&db).await;
    moderate(&db, ADMIN, "ban", MODERATOR).await;
    moderate(&db, OTHER_ADMIN, "ban", ADMIN).await;
    for user in [MODERATOR, ADMIN] {
        for action in ["ban", "unban"] {
            let (status, body) = moderate(&db, user, action, EDITOR).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{user} {action}: {body}");
            assert_eq!(body["code"], "banned", "{user} {action}");
        }
        let (status, body) = moderation_as(&db, Some(user), EDITOR).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{user}: {body}");
        assert_eq!(body["code"], "banned", "{user}");
    }
}

#[sqlx::test]
async fn banning_again_or_unbanning_the_unbanned_changes_nothing(db: PgPool) {
    cast(&db).await;
    moderate(&db, MODERATOR, "ban", EDITOR).await;
    sqlx::query("UPDATE contributor SET banned_at = '2026-01-01' WHERE username = $1")
        .bind(EDITOR)
        .execute(&db)
        .await
        .unwrap();
    let first = ban_of(&db, EDITOR).await;

    for user in [MODERATOR, OTHER_MODERATOR, ADMIN] {
        let (status, body) = moderate(&db, user, "ban", EDITOR).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{user}: {body}");
    }
    assert_eq!(ban_of(&db, EDITOR).await, first);
    assert_eq!(first.1.as_deref(), Some(MODERATOR));

    let (status, body) = moderate(&db, MODERATOR, "unban", TRUSTED).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(ban_of(&db, TRUSTED).await, (None, None));
}

#[sqlx::test]
async fn banning_no_one_is_not_found(db: PgPool) {
    cast(&db).await;
    for action in ["ban", "unban"] {
        // The system Contributor is no one's account, so isn't found
        for username in ["nobody_here", "system"] {
            let (status, body) = moderate(&db, ADMIN, action, username).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{action} {username}: {body}");
        }
    }
    let (status, _) = moderation_as(&db, Some(ADMIN), "nobody_here").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn moderators_and_admins_read_who_banned_an_account_and_when(db: PgPool) {
    cast(&db).await;
    let (status, body) = moderation_as(&db, Some(MODERATOR), EDITOR).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["banned_at"], Value::Null, "{body}");
    assert_eq!(body["banned_by"], Value::Null, "{body}");
    assert_eq!(body["can_ban"], true, "{body}");

    moderate(&db, MODERATOR, "ban", EDITOR).await;
    sqlx::query("UPDATE contributor SET banned_at = '2026-01-02T03:04:05Z' WHERE username = $1")
        .bind(EDITOR)
        .execute(&db)
        .await
        .unwrap();
    for user in [MODERATOR, ADMIN] {
        let (status, body) = moderation_as(&db, Some(user), "EDITOR").await;
        assert_eq!(status, StatusCode::OK, "{user}: {body}");
        assert_eq!(body["banned_at"], "2026-01-02T03:04:05Z", "{user}");
        assert_eq!(body["banned_by"], MODERATOR, "{user}");
    }
}

/// Whether the caller may ban or unban them, so the website offers only what the API allows.
#[sqlx::test]
async fn moderation_says_whether_you_may_ban_them(db: PgPool) {
    cast(&db).await;
    for (user, target, may) in [
        (MODERATOR, TRUSTED, true),
        (MODERATOR, OTHER_MODERATOR, false),
        (MODERATOR, ADMIN, false),
        (MODERATOR, MODERATOR, false),
        (ADMIN, MODERATOR, true),
        (ADMIN, OTHER_ADMIN, true),
        (ADMIN, ADMIN, false),
    ] {
        let (status, body) = moderation_as(&db, Some(user), target).await;
        assert_eq!(status, StatusCode::OK, "{user} reads {target}: {body}");
        assert_eq!(body["can_ban"], may, "{user} reads {target}");
    }
}

#[sqlx::test]
async fn only_moderators_and_admins_read_moderation(db: PgPool) {
    cast(&db).await;
    for user in [EDITOR, TRUSTED] {
        let (status, body) = moderation_as(&db, Some(user), EDITOR).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{user}: {body}");
        assert_eq!(body["code"], "not_allowed", "{user}");
    }
    let (status, _) = moderation_as(&db, None, EDITOR).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

/// The public router has none of them. See ADR 0014
#[sqlx::test]
async fn the_public_router_neither_bans_nor_says_who_is_banned(db: PgPool) {
    cast(&db).await;
    moderate(&db, ADMIN, "ban", EDITOR).await;
    for action in ["ban", "unban"] {
        let (status, _) = post_json_as(
            padb_api::public_router(db.clone()),
            &format!("/contributors/{TRUSTED}/{action}"),
            Some(&token(ADMIN)),
            &json!({}),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{action}");
    }
    assert_eq!(ban_of(&db, TRUSTED).await, (None, None));
    for uri in [
        format!("/contributors/{EDITOR}/moderation"),
        format!("/v1/contributors/{EDITOR}/moderation"),
    ] {
        let (status, _) = get_json(padb_api::public_router(db.clone()), &uri).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
    }
    let (_, profile) = get_json(
        padb_api::public_router(db.clone()),
        &format!("/v1/contributors/{EDITOR}"),
    )
    .await;
    assert!(profile.get("banned_at").is_none(), "{profile}");
    assert!(profile.get("banned_by").is_none(), "{profile}");
}
