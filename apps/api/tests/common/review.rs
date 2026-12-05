//! What tests of review share: a cast of Contributors, one at each standing and role, and calls made as each. See ADR
//! 0012 and ADR 0013

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::tokens::token;
use super::{
    add_contributor, add_contributor_in_review, get_json, get_json_as, internal_router,
    patch_json_as, post_json_as,
};

/// The Better Auth users each test may act as, each with the same username.
pub const NEWCOMER: &str = "newcomer";
pub const EDITOR: &str = "editor";
pub const TRUSTED: &str = "trusted";
pub const MODERATOR: &str = "moderator_1";
pub const ADMIN: &str = "admin_1";

/// Makes the Contributors: a newcomer in review, an editor past it, and one of each role above Contributor.
pub async fn cast(db: &PgPool) {
    add_contributor_in_review(db, NEWCOMER, NEWCOMER).await;
    add_contributor(db, EDITOR, EDITOR).await;
    for (user, role) in [
        (TRUSTED, "trusted_contributor"),
        (MODERATOR, "moderator"),
        (ADMIN, "admin"),
    ] {
        let id = add_contributor(db, user, user).await;
        set_role(db, id, role).await;
    }
}

pub async fn set_role(db: &PgPool, contributor: Uuid, role: &str) {
    sqlx::query("UPDATE contributor SET role = $2::text::role WHERE id = $1")
        .bind(contributor)
        .bind(role)
        .execute(db)
        .await
        .unwrap();
}

pub fn id_of(body: &Value) -> Uuid {
    Uuid::parse_str(body["id"].as_str().unwrap()).unwrap()
}

/// Creates a Park as `user`, answering its status and body.
pub async fn create_as(db: &PgPool, user: &str, park: Value) -> (StatusCode, Value) {
    post_json_as(
        internal_router(db.clone()),
        "/parks",
        Some(&token(user)),
        &park,
    )
    .await
}

/// Updates the Park `park` as `user`, answering its status and body.
pub async fn update_as(db: &PgPool, user: &str, park: Uuid, body: Value) -> (StatusCode, Value) {
    patch_json_as(
        internal_router(db.clone()),
        &format!("/parks/{park}"),
        Some(&token(user)),
        &body,
    )
    .await
}

/// A live Park made by the editor, returning it as saved.
pub async fn live_park(db: &PgPool, park: Value) -> Value {
    let (status, body) = create_as(db, EDITOR, park).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body
}

/// A Pending update of `park` by the newcomer, returning the Revision's ID.
pub async fn pending_update(db: &PgPool, park: Uuid, body: Value) -> Uuid {
    let (status, body) = update_as(db, NEWCOMER, park, body).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    id_of(&body)
}

pub async fn queue_as(db: &PgPool, user: &str) -> (StatusCode, Value) {
    get_json_as(
        internal_router(db.clone()),
        "/revisions?state=pending",
        Some(&token(user)),
    )
    .await
}

pub async fn accept_as(db: &PgPool, user: &str, revision: Uuid) -> (StatusCode, Value) {
    post_json_as(
        internal_router(db.clone()),
        &format!("/revisions/{revision}/accept"),
        Some(&token(user)),
        &json!({}),
    )
    .await
}

pub async fn reject_as(
    db: &PgPool,
    user: &str,
    revision: Uuid,
    body: Value,
) -> (StatusCode, Value) {
    post_json_as(
        internal_router(db.clone()),
        &format!("/revisions/{revision}/reject"),
        Some(&token(user)),
        &body,
    )
    .await
}

/// `user`'s own Revisions, newest first, as "Your Revisions" lists them.
pub async fn revisions_of(db: &PgPool, user: &str) -> Vec<Value> {
    let (status, page) = get_json_as(
        internal_router(db.clone()),
        "/contributors/me/revisions",
        Some(&token(user)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{page}");
    page["revisions"].as_array().unwrap().clone()
}

/// The IDs of the Revisions on a page of them, in order.
pub fn ids(page: &Value) -> Vec<Uuid> {
    page["revisions"]
        .as_array()
        .unwrap()
        .iter()
        .map(id_of)
        .collect()
}

/// How the Revision `revision` was Rejected, as stored.
#[derive(Debug, PartialEq, sqlx::FromRow)]
pub struct Rejection {
    pub state: String,
    /// Who Rejected it, by username
    pub rejected_by: Option<String>,
    pub rejected_at: Option<String>,
    pub rejected_reason: Option<String>,
    pub rejected_with_record: bool,
}

pub async fn rejection_of(db: &PgPool, revision: Uuid) -> Rejection {
    sqlx::query_as(
        "SELECT r.state, rejecter.username AS rejected_by, r.rejected_at::text, r.rejected_reason,
             r.rejected_with_record
         FROM revision r LEFT JOIN contributor rejecter ON rejecter.id = r.rejected_by
         WHERE r.id = $1",
    )
    .bind(revision)
    .fetch_one(db)
    .await
    .unwrap()
}

pub async fn public_park(db: &PgPool, id: Uuid) -> (StatusCode, Value) {
    get_json(
        padb_api::public_router(db.clone()),
        &format!("/v1/parks/{id}"),
    )
    .await
}

pub fn alton_towers() -> Value {
    json!({
        "name_history": [{ "name": "Alton Towers" }],
        "country": "GB",
        "status_history": [{ "status": "operating", "began": "1980" }],
        "areas": [{ "name": "Forbidden Valley" }],
    })
}
