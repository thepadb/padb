//! The maintainer's `padb-api admin` commands: setting Contributors' roles, and banning and unbanning them.

mod common;

use axum::http::StatusCode;
use common::tokens::token;
use common::{
    add_contributor, add_contributor_in_review, internal_router, post_json_as, run_admin_binary,
};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn admin(db: &PgPool, args: &[&str]) -> Result<String, String> {
    padb_api::admin::run(db, &common::args(args)).await
}

async fn role_of(db: &PgPool, username: &str) -> String {
    sqlx::query_scalar("SELECT role::text FROM contributor WHERE username = $1")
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
async fn setting_a_role_changes_a_contributors_role(db: PgPool) {
    add_contributor(&db, "user-1", "coaster_fan").await;
    for role in ["trusted_contributor", "moderator", "admin", "contributor"] {
        // Usernames are unique ignoring case, so any case finds them
        let said = admin(&db, &["set-role", "Coaster_Fan", role])
            .await
            .unwrap();
        assert_eq!(said, format!("coaster_fan is now {role}"));
        assert_eq!(role_of(&db, "coaster_fan").await, role);
    }
}

/// `role_changed_at` and `role_changed_by`, the username of who last changed `username`'s role.
async fn role_change_of(db: &PgPool, username: &str) -> (Option<String>, Option<String>) {
    sqlx::query_as(
        "SELECT c.role_changed_at::text, b.username
         FROM contributor c LEFT JOIN contributor b ON b.id = c.role_changed_by
         WHERE c.username = $1",
    )
    .bind(username)
    .fetch_one(db)
    .await
    .unwrap()
}

/// Who changed a role, `role_changed_by`, is the system Contributor from the command line, and when is recorded.
#[sqlx::test]
async fn setting_a_role_records_the_system_contributor_and_when(db: PgPool) {
    add_contributor(&db, "user-1", "coaster_fan").await;
    assert_eq!(role_change_of(&db, "coaster_fan").await, (None, None));
    admin(&db, &["set-role", "coaster_fan", "moderator"])
        .await
        .unwrap();
    let (changed_at, changed_by) = role_change_of(&db, "coaster_fan").await;
    assert!(changed_at.is_some());
    assert_eq!(changed_by.as_deref(), Some("system"));
}

/// Setting the role they already have changes nothing, not even who last changed it, or when.
#[sqlx::test]
async fn setting_the_role_they_have_changes_nothing(db: PgPool) {
    let moderator = add_contributor(&db, "user-2", "moderator_1").await;
    add_contributor(&db, "user-1", "coaster_fan").await;
    sqlx::query(
        "UPDATE contributor SET role = 'moderator', role_changed_at = '2026-01-01', role_changed_by = $1
         WHERE username = 'coaster_fan'",
    )
    .bind(moderator)
    .execute(&db)
    .await
    .unwrap();
    let said = admin(&db, &["set-role", "coaster_fan", "moderator"])
        .await
        .unwrap();
    assert_eq!(said, "coaster_fan is already moderator");
    assert_eq!(
        role_change_of(&db, "coaster_fan").await,
        (
            Some("2026-01-01 00:00:00+00".to_owned()),
            Some("moderator_1".to_owned())
        )
    );
}

#[sqlx::test]
async fn setting_an_unknown_role_changes_nothing(db: PgPool) {
    add_contributor(&db, "user-1", "coaster_fan").await;
    let error = admin(&db, &["set-role", "coaster_fan", "overlord"])
        .await
        .unwrap_err();
    assert!(error.contains("\"overlord\" is not a role"), "{error}");
    assert!(error.contains("trusted_contributor"), "{error}");
    assert_eq!(role_of(&db, "coaster_fan").await, "contributor");
}

/// A ban is checked on every write, so it needs no new sign-in, and the next write after unbanning succeeds.
#[sqlx::test]
async fn a_ban_refuses_the_next_write_until_unbanned(db: PgPool) {
    add_contributor(&db, "user-1", "vandal").await;
    assert_eq!(create_park_as(&db, "user-1").await.0, StatusCode::CREATED);

    assert_eq!(
        admin(&db, &["ban", "vandal"]).await.unwrap(),
        "vandal is banned"
    );
    let (status, body) = create_park_as(&db, "user-1").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "banned");

    assert_eq!(
        admin(&db, &["unban", "vandal"]).await.unwrap(),
        "vandal is no longer banned"
    );
    assert_eq!(create_park_as(&db, "user-1").await.0, StatusCode::CREATED);
}

/// Promoting passes a Contributor through review, so their next save goes live; promoting again keeps when they first passed.
#[sqlx::test]
async fn promoting_makes_the_next_save_go_live(db: PgPool) {
    add_contributor_in_review(&db, "user-1", "newcomer").await;
    assert_eq!(create_park_as(&db, "user-1").await.0, StatusCode::ACCEPTED);

    assert_eq!(
        admin(&db, &["promote", "Newcomer"]).await.unwrap(),
        "newcomer has passed review"
    );
    assert_eq!(create_park_as(&db, "user-1").await.0, StatusCode::CREATED);

    sqlx::query(
        "UPDATE contributor SET review_passed_at = '2026-01-01' WHERE username = 'newcomer'",
    )
    .execute(&db)
    .await
    .unwrap();
    admin(&db, &["promote", "newcomer"]).await.unwrap();
    let kept: bool = sqlx::query_scalar(
        "SELECT review_passed_at = '2026-01-01' FROM contributor WHERE username = 'newcomer'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!(kept);
}

/// Banning again keeps when they were first banned.
#[sqlx::test]
async fn banning_twice_keeps_the_first_ban(db: PgPool) {
    add_contributor(&db, "user-1", "vandal").await;
    admin(&db, &["ban", "vandal"]).await.unwrap();
    sqlx::query("UPDATE contributor SET banned_at = '2026-01-01' WHERE username = 'vandal'")
        .execute(&db)
        .await
        .unwrap();
    admin(&db, &["ban", "vandal"]).await.unwrap();
    let still: bool = sqlx::query_scalar(
        "SELECT banned_at = '2026-01-01' FROM contributor WHERE username = 'vandal'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!(still);
}

/// Who banned an account, `banned_by`, is the system Contributor from the command line, and an unban clears it.
#[sqlx::test]
async fn a_ban_from_the_command_line_is_by_the_system_contributor(db: PgPool) {
    add_contributor(&db, "user-1", "vandal").await;
    admin(&db, &["ban", "vandal"]).await.unwrap();
    assert_eq!(banned_by(&db, "vandal").await.as_deref(), Some("system"));
    admin(&db, &["unban", "vandal"]).await.unwrap();
    assert_eq!(banned_by(&db, "vandal").await, None);
}

/// Banning again keeps who first banned them, as well as when.
#[sqlx::test]
async fn banning_again_keeps_who_first_banned_them(db: PgPool) {
    let moderator = add_contributor(&db, "user-2", "moderator_1").await;
    add_contributor(&db, "user-1", "vandal").await;
    sqlx::query(
        "UPDATE contributor SET banned_at = '2026-01-01', banned_by = $1 WHERE username = 'vandal'",
    )
    .bind(moderator)
    .execute(&db)
    .await
    .unwrap();
    admin(&db, &["ban", "vandal"]).await.unwrap();
    assert_eq!(
        banned_by(&db, "vandal").await.as_deref(),
        Some("moderator_1")
    );
}

/// The username of whoever banned `username`, or none while they aren't banned.
async fn banned_by(db: &PgPool, username: &str) -> Option<String> {
    sqlx::query_scalar(
        "SELECT b.username FROM contributor c LEFT JOIN contributor b ON b.id = c.banned_by
         WHERE c.username = $1",
    )
    .bind(username)
    .fetch_one(db)
    .await
    .unwrap()
}

/// Including the system Contributor, which is no one's account, so has no role to give and nothing to ban.
#[sqlx::test]
async fn an_unknown_username_is_a_clear_error(db: PgPool) {
    for args in [
        ["set-role", "nobody", "admin"].as_slice(),
        &["ban", "nobody"],
        &["promote", "nobody"],
        &["unban", "nobody"],
        &["ban", "system"],
    ] {
        let error = admin(&db, args).await.unwrap_err();
        let username = args[1];
        assert_eq!(
            error,
            format!("no Contributor has the username {username:?}"),
            "{args:?}"
        );
    }
}

#[sqlx::test]
async fn an_unknown_command_lists_the_commands(db: PgPool) {
    for args in [
        ["delete", "vandal"].as_slice(),
        &["ban"],
        &["set-role", "vandal"],
        &[],
    ] {
        let error = admin(&db, args).await.unwrap_err();
        assert!(error.contains("padb-api admin ban <username>"), "{error}");
    }
}

/// Every role `set-role` offers is one the database has, and none is left out.
#[sqlx::test]
async fn set_role_offers_every_role(db: PgPool) {
    let roles: Vec<String> = sqlx::query_scalar("SELECT unnest(enum_range(NULL::role))::text")
        .fetch_all(&db)
        .await
        .unwrap();
    assert_eq!(roles, padb_api::admin::ROLES);
}

#[sqlx::test]
async fn the_binary_runs_each_command(db: PgPool) {
    add_contributor(&db, "user-1", "coaster_fan").await;
    for (args, said) in [
        (
            ["set-role", "coaster_fan", "admin"].as_slice(),
            "coaster_fan is now admin",
        ),
        (&["ban", "coaster_fan"], "coaster_fan is banned"),
        (&["unban", "coaster_fan"], "coaster_fan is no longer banned"),
    ] {
        assert_eq!(run_admin_binary(&db, args).await, (true, said.to_owned()));
    }
    assert_eq!(role_of(&db, "coaster_fan").await, "admin");
    assert_eq!(
        run_admin_binary(&db, &["ban", "nobody"]).await,
        (
            false,
            "no Contributor has the username \"nobody\"".to_owned()
        )
    );
}
