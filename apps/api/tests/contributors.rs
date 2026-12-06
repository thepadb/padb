//! Onboarding: a signed-in person creates their Contributor by choosing a username and accepting the terms. See ADR 0013

mod common;

use axum::http::StatusCode;
use common::tokens::{TERMS_VERSION, Token, token};
use common::{
    add_contributor, delete_as, feed_entries, get_json_as, internal_router,
    internal_router_with_terms, patch_json_as, post_json_as, revisions,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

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

async fn rename(db: &PgPool, user: &str, username: &str) -> (StatusCode, Value) {
    patch_json_as(
        internal_router(db.clone()),
        "/contributors/me",
        Some(&token(user)),
        &json!({ "username": username }),
    )
    .await
}

#[sqlx::test]
async fn a_contributor_can_change_their_username(db: PgPool) {
    let (_, created) = onboard(&db, "user-1", &onboarding("alice")).await;
    let (status, renamed) = rename(&db, "user-1", "Alice_B").await;
    assert_eq!(status, StatusCode::OK, "{renamed}");
    assert_eq!(renamed["id"], created["id"]);
    assert_eq!(renamed["username"], "Alice_B");
    assert_eq!(renamed["terms_version"], TERMS_VERSION);
    let (_, found) = me(&db, "user-1").await;
    assert_eq!(found, renamed);
}

#[sqlx::test]
async fn a_contributor_can_change_only_the_case_of_their_username(db: PgPool) {
    onboard(&db, "user-1", &onboarding("alice")).await;
    let (status, renamed) = rename(&db, "user-1", "ALICE").await;
    assert_eq!(status, StatusCode::OK, "{renamed}");
    assert_eq!(renamed["username"], "ALICE");
}

#[sqlx::test]
async fn a_rename_refuses_broken_and_reserved_usernames(db: PgPool) {
    onboard(&db, "user-1", &onboarding("alice")).await;
    for username in [
        "ab",
        &"a".repeat(31),
        "ali ce",
        "alicé",
        "",
        "system",
        "PADB",
        "Deleted-Alice",
    ] {
        let (status, body) = rename(&db, "user-1", username).await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{username}: {body}"
        );
        assert_eq!(body["field"], "username", "{username}");
    }
    let (_, found) = me(&db, "user-1").await;
    assert_eq!(found["username"], "alice");
}

#[sqlx::test]
async fn a_rename_refuses_a_username_taken_in_any_case(db: PgPool) {
    onboard(&db, "user-1", &onboarding("alice")).await;
    onboard(&db, "user-2", &onboarding("JustCarty")).await;
    for username in ["JustCarty", "justcarty"] {
        let (status, body) = rename(&db, "user-1", username).await;
        assert_eq!(status, StatusCode::CONFLICT, "{username}: {body}");
        assert_eq!(body["field"], "username");
    }
    let (_, found) = me(&db, "user-1").await;
    assert_eq!(found["username"], "alice");
}

#[sqlx::test]
async fn a_rename_needs_an_onboarded_contributor(db: PgPool) {
    let (status, body) = rename(&db, "user-1", "alice").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["code"], "no_contributor");
    // Made before onboarding existed, so with no terms accepted
    sqlx::query("INSERT INTO contributor (auth_user_id, username) VALUES ('user-2', 'old_name')")
        .execute(&db)
        .await
        .unwrap();
    let (status, body) = rename(&db, "user-2", "alice").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["code"], "no_contributor");
}

/// Like a save, a rename waits until they've accepted the current terms.
#[sqlx::test]
async fn a_contributor_on_old_terms_cannot_rename(db: PgPool) {
    onboard(&db, "user-1", &onboarding("alice")).await;
    sqlx::query(
        "UPDATE contributor SET terms_version = '2000-01-01' WHERE auth_user_id = 'user-1'",
    )
    .execute(&db)
    .await
    .unwrap();
    let (status, body) = rename(&db, "user-1", "alice_b").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["code"], "terms_outdated");
    let username: String =
        sqlx::query_scalar("SELECT username FROM contributor WHERE auth_user_id = 'user-1'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(username, "alice");
}

/// A ban stops renames too, so a banned Contributor can't put abuse beside their old edits.
#[sqlx::test]
async fn a_banned_contributor_cannot_rename(db: PgPool) {
    onboard(&db, "user-1", &onboarding("alice")).await;
    sqlx::query("UPDATE contributor SET banned_at = now(), banned_by = '00000000-0000-7000-8000-000000000001' WHERE auth_user_id = 'user-1'")
        .execute(&db)
        .await
        .unwrap();
    let (status, body) = rename(&db, "user-1", "alice_b").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["code"], "banned");
    let (_, found) = me(&db, "user-1").await;
    assert_eq!(found["username"], "alice");
}

#[sqlx::test]
async fn a_rename_without_a_token_is_refused(db: PgPool) {
    let (status, _) = patch_json_as(
        internal_router(db.clone()),
        "/contributors/me",
        None,
        &json!({ "username": "alice" }),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

/// Revisions link to their Contributor by ID, so a rename shows on every one, and is itself no Revision or Change Feed entry.
#[sqlx::test]
async fn a_rename_shows_on_old_revisions_and_writes_none(db: PgPool) {
    add_contributor(&db, "user-1", "alice").await;
    let (status, park) = post_json_as(
        internal_router(db.clone()),
        "/parks",
        Some(&token("user-1")),
        &json!({ "name_history": [{ "name": "Alton Towers" }], "country": "GB" }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{park}");
    let before = revisions(&db).await;
    let feed = feed_entries(&db).await;
    assert_eq!(before.len(), 1);

    let (status, body) = rename(&db, "user-1", "alice_b").await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let after = revisions(&db).await;
    assert_eq!(after.len(), 1, "a rename wrote a Revision");
    assert_eq!(after[0].username, "alice_b");
    assert_eq!(
        feed_entries(&db).await,
        feed,
        "a rename wrote a Change Feed entry"
    );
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

/// The terms in force once they change from `TERMS_VERSION`, the version everyone in these tests onboarded on.
const NEW_TERMS_VERSION: &str = "2027-01-01";

/// What accepting `version` of the terms answers, for `user`, with `NEW_TERMS_VERSION` in force.
async fn accept_terms(db: &PgPool, user: &str, version: &str) -> (StatusCode, Value) {
    post_json_as(
        internal_router_with_terms(db.clone(), NEW_TERMS_VERSION),
        "/contributors/me/terms",
        Some(&token(user)),
        &json!({ "terms_version": version }),
    )
    .await
}

/// What saving a new Park answers, for `user`, with `NEW_TERMS_VERSION` in force.
async fn save_after_terms_change(db: &PgPool, user: &str) -> (StatusCode, Value) {
    post_json_as(
        internal_router_with_terms(db.clone(), NEW_TERMS_VERSION),
        "/parks",
        Some(&token(user)),
        &json!({ "name_history": [{ "name": "Alton Towers" }], "country": "GB" }),
    )
    .await
}

#[sqlx::test]
async fn once_the_terms_change_a_contributor_on_the_old_ones_cannot_save(db: PgPool) {
    onboard(&db, "user-1", &onboarding("alice")).await;
    let (status, body) = save_after_terms_change(&db, "user-1").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["code"], "terms_outdated");
}

#[sqlx::test]
async fn accepting_the_current_terms_lets_a_contributor_save_again(db: PgPool) {
    onboard(&db, "user-1", &onboarding("alice")).await;
    sqlx::query(
        "UPDATE contributor SET terms_accepted_at = '2026-12-01' WHERE auth_user_id = 'user-1'",
    )
    .execute(&db)
    .await
    .unwrap();
    let (status, accepted) = accept_terms(&db, "user-1", NEW_TERMS_VERSION).await;
    assert_eq!(status, StatusCode::OK, "{accepted}");
    assert_eq!(accepted["username"], "alice");
    assert_eq!(accepted["terms_version"], NEW_TERMS_VERSION);

    // Saved, though Pending: onboarding leaves a Contributor in review. See ADR 0013
    let (status, body) = save_after_terms_change(&db, "user-1").await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    let accepted_now: bool = sqlx::query_scalar(
        "SELECT terms_accepted_at > now() - interval '1 minute' FROM contributor WHERE auth_user_id = 'user-1'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert!(accepted_now, "terms_accepted_at wasn't moved on");
}

#[sqlx::test]
async fn accepting_terms_that_are_not_current_is_refused(db: PgPool) {
    onboard(&db, "user-1", &onboarding("alice")).await;
    for version in [TERMS_VERSION, "2099-01-01", ""] {
        let (status, body) = accept_terms(&db, "user-1", version).await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{version}: {body}"
        );
        assert_eq!(body["field"], "terms_version");
    }
    let (status, _) = save_after_terms_change(&db, "user-1").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

/// Accepting terms isn't onboarding: there's no username yet to save with.
#[sqlx::test]
async fn accepting_terms_needs_an_onboarded_contributor(db: PgPool) {
    let (status, body) = accept_terms(&db, "user-1", NEW_TERMS_VERSION).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["code"], "no_contributor");
    // Made before onboarding existed, so with no terms accepted
    sqlx::query("INSERT INTO contributor (auth_user_id, username) VALUES ('user-2', 'old_name')")
        .execute(&db)
        .await
        .unwrap();
    let (status, body) = accept_terms(&db, "user-2", NEW_TERMS_VERSION).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["code"], "no_contributor");
}

#[sqlx::test]
async fn accepting_terms_without_a_token_is_refused(db: PgPool) {
    let (status, _) = post_json_as(
        internal_router_with_terms(db.clone(), NEW_TERMS_VERSION),
        "/contributors/me/terms",
        None,
        &json!({ "terms_version": NEW_TERMS_VERSION }),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

/// A ban stops accepting changed terms too, so a banned Contributor's terms stay as they were.
#[sqlx::test]
async fn a_banned_contributor_cannot_accept_terms(db: PgPool) {
    onboard(&db, "user-1", &onboarding("alice")).await;
    sqlx::query("UPDATE contributor SET banned_at = now(), banned_by = '00000000-0000-7000-8000-000000000001' WHERE auth_user_id = 'user-1'")
        .execute(&db)
        .await
        .unwrap();
    let (status, body) = accept_terms(&db, "user-1", NEW_TERMS_VERSION).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["code"], "banned");
    let version: String =
        sqlx::query_scalar("SELECT terms_version FROM contributor WHERE auth_user_id = 'user-1'")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(version, TERMS_VERSION);
}

async fn delete_me(db: &PgPool, user: &str) -> (StatusCode, Value) {
    delete_as(
        internal_router(db.clone()),
        "/contributors/me",
        Some(&token(user)),
    )
    .await
}

/// What is left of the Contributor `id`: its username and Better Auth user ID.
async fn stored(db: &PgPool, id: Uuid) -> (String, Option<String>) {
    sqlx::query_as("SELECT username, auth_user_id FROM contributor WHERE id = $1")
        .bind(id)
        .fetch_one(db)
        .await
        .unwrap()
}

/// `deleted-` and the end of `id`, the random part of a UUIDv7, so two deleted Contributors never share one. See ADR 0008
fn deleted_username(id: Uuid) -> String {
    format!("deleted-{}", &id.simple().to_string()[20..])
}

#[sqlx::test]
async fn deleting_your_account_anonymises_your_contributor(db: PgPool) {
    let id = add_contributor(&db, "user-1", "alice").await;
    let (status, body) = delete_me(&db, "user-1").await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(stored(&db, id).await, (deleted_username(id), None));
}

/// Their edits stay published, shown as the deleted username, and deleting writes no Revision or Change Feed entry.
#[sqlx::test]
async fn a_deleted_contributors_revisions_stay_under_the_deleted_username(db: PgPool) {
    let id = add_contributor(&db, "user-1", "alice").await;
    let (status, park) = post_json_as(
        internal_router(db.clone()),
        "/parks",
        Some(&token("user-1")),
        &json!({ "name_history": [{ "name": "Alton Towers" }], "country": "GB" }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{park}");
    let feed = feed_entries(&db).await;

    delete_me(&db, "user-1").await;

    let after = revisions(&db).await;
    assert_eq!(after.len(), 1, "deleting changed the Revisions");
    assert_eq!(after[0].username, deleted_username(id));
    assert_eq!(
        feed_entries(&db).await,
        feed,
        "deleting wrote a Change Feed entry"
    );
}

/// Their token lives on until it expires, but it no longer belongs to any Contributor.
#[sqlx::test]
async fn a_deleted_contributors_old_token_cannot_write(db: PgPool) {
    add_contributor(&db, "user-1", "alice").await;
    delete_me(&db, "user-1").await;
    let (status, body) = post_json_as(
        internal_router(db.clone()),
        "/parks",
        Some(&token("user-1")),
        &json!({ "name_history": [{ "name": "Alton Towers" }], "country": "GB" }),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["code"], "no_contributor");
    let (status, body) = rename(&db, "user-1", "alice_again").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    let (status, _) = me(&db, "user-1").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// The website deletes the Better Auth user after; if that fails, the person retries the whole deletion.
#[sqlx::test]
async fn deleting_again_or_with_no_contributor_succeeds(db: PgPool) {
    let id = add_contributor(&db, "user-1", "alice").await;
    delete_me(&db, "user-1").await;
    let (status, body) = delete_me(&db, "user-1").await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(stored(&db, id).await, (deleted_username(id), None));
    let (status, body) = delete_me(&db, "never-onboarded").await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
}

/// Anyone may leave: a ban, old terms or never finishing onboarding don't keep their name on PADB.
#[sqlx::test]
async fn any_contributor_can_delete_their_account(db: PgPool) {
    let banned = add_contributor(&db, "user-1", "vandal").await;
    sqlx::query("UPDATE contributor SET banned_at = now(), banned_by = '00000000-0000-7000-8000-000000000001' WHERE id = $1")
        .bind(banned)
        .execute(&db)
        .await
        .unwrap();
    let lapsed = add_contributor(&db, "user-2", "lapsed").await;
    sqlx::query("UPDATE contributor SET terms_version = '2000-01-01' WHERE id = $1")
        .bind(lapsed)
        .execute(&db)
        .await
        .unwrap();
    // Made before onboarding existed, so with no terms accepted
    let early: Uuid = sqlx::query_scalar(
        "INSERT INTO contributor (auth_user_id, username) VALUES ('user-3', 'early') RETURNING id",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    for (user, id) in [("user-1", banned), ("user-2", lapsed), ("user-3", early)] {
        let (status, body) = delete_me(&db, user).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{user}: {body}");
        assert_eq!(
            stored(&db, id).await,
            (deleted_username(id), None),
            "{user}"
        );
    }
}

#[sqlx::test]
async fn deleting_leaves_other_contributors_alone(db: PgPool) {
    add_contributor(&db, "user-1", "alice").await;
    let bob = add_contributor(&db, "user-2", "bob").await;
    delete_me(&db, "user-1").await;
    assert_eq!(
        stored(&db, bob).await,
        ("bob".to_owned(), Some("user-2".to_owned()))
    );
}

#[sqlx::test]
async fn deleting_without_a_token_is_refused(db: PgPool) {
    let id = add_contributor(&db, "user-1", "alice").await;
    let (status, _) = delete_as(internal_router(db.clone()), "/contributors/me", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        stored(&db, id).await,
        ("alice".to_owned(), Some("user-1".to_owned()))
    );
}
