//! Calls the routers in-process, as a consumer would over HTTP.

#![allow(dead_code)]

pub mod review;
pub mod tokens;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

/// The internal router, checking tokens against the test key and taking `tokens::TERMS_VERSION` as current.
pub fn internal_router(db: PgPool) -> Router {
    padb_api::internal_router(db, tokens::config())
}

/// The internal router, as `internal_router` but with `terms_version` as the current contributor terms.
pub fn internal_router_with_terms(db: PgPool, terms_version: &str) -> Router {
    padb_api::internal_router(
        db,
        padb_api::InternalConfig {
            terms_version: terms_version.to_owned(),
            ..tokens::config()
        },
    )
}

/// The internal router, as `internal_router` but leaving review once Accepted exceeds Rejected by `review_threshold`.
pub fn internal_router_with_threshold(db: PgPool, review_threshold: i64) -> Router {
    padb_api::internal_router(
        db,
        padb_api::InternalConfig {
            review_threshold,
            ..tokens::config()
        },
    )
}

/// `args` as a command's arguments, as `std::env::args` gives them.
pub fn args(args: &[&str]) -> Vec<String> {
    args.iter().map(|arg| (*arg).to_owned()).collect()
}

/// The Better Auth user that `post_json` and `patch_json` save as, and their Contributor's username.
pub const EDITOR: &str = "park-editor";
pub const EDITOR_USERNAME: &str = "park_editor";

/// Makes the onboarded Contributor for the Better Auth user `user`, past review so their saves go live, returning its ID.
pub async fn add_contributor(db: &PgPool, user: &str, username: &str) -> Uuid {
    let id = add_contributor_in_review(db, user, username).await;
    sqlx::query("UPDATE contributor SET review_passed_at = now() WHERE id = $1")
        .bind(id)
        .execute(db)
        .await
        .unwrap();
    id
}

/// Makes the onboarded Contributor for the Better Auth user `user`, in review as onboarding leaves them, so their saves are Pending, returning its ID.
pub async fn add_contributor_in_review(db: &PgPool, user: &str, username: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO contributor (auth_user_id, username, terms_accepted_at, terms_version)
         VALUES ($1, $2, now(), $3) RETURNING id",
    )
    .bind(user)
    .bind(username)
    .bind(tokens::TERMS_VERSION)
    .fetch_one(db)
    .await
    .unwrap()
}

/// The internal router, with `EDITOR`'s Contributor made, past review, so `post_json` and `patch_json` save live.
pub async fn editor_router(db: &PgPool) -> Router {
    sqlx::query(
        "INSERT INTO contributor (auth_user_id, username, terms_accepted_at, terms_version, review_passed_at)
         VALUES ($1, $2, now(), $3, now()) ON CONFLICT DO NOTHING",
    )
    .bind(EDITOR)
    .bind(EDITOR_USERNAME)
    .bind(tokens::TERMS_VERSION)
    .execute(db)
    .await
    .unwrap();
    internal_router(db.clone())
}

pub async fn send(router: Router, request: Request<Body>) -> (StatusCode, String) {
    let response = router.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

pub async fn get(router: Router, uri: &str) -> (StatusCode, String) {
    send(router, Request::get(uri).body(Body::empty()).unwrap()).await
}

pub async fn get_json(router: Router, uri: &str) -> (StatusCode, Value) {
    let (status, body) = get(router, uri).await;
    (status, serde_json::from_str(&body).unwrap_or(Value::Null))
}

/// A POST sent as `EDITOR`.
pub async fn post_json(router: Router, uri: &str, body: &Value) -> (StatusCode, Value) {
    let token = tokens::token(EDITOR);
    send_json(router, Method::POST, uri, Some(&token), body).await
}

/// A PATCH sent as `EDITOR`.
pub async fn patch_json(router: Router, uri: &str, body: &Value) -> (StatusCode, Value) {
    let token = tokens::token(EDITOR);
    send_json(router, Method::PATCH, uri, Some(&token), body).await
}

/// A PATCH sent with `token` as its bearer token, when there is one.
pub async fn patch_json_as(
    router: Router,
    uri: &str,
    token: Option<&str>,
    body: &Value,
) -> (StatusCode, Value) {
    send_json(router, Method::PATCH, uri, token, body).await
}

/// A GET sent with `token` as its bearer token, when there is one.
pub async fn get_json_as(router: Router, uri: &str, token: Option<&str>) -> (StatusCode, Value) {
    send_as(router, Request::get(uri), token, Body::empty()).await
}

/// A POST sent with `token` as its bearer token, when there is one.
pub async fn post_json_as(
    router: Router,
    uri: &str,
    token: Option<&str>,
    body: &Value,
) -> (StatusCode, Value) {
    send_json(router, Method::POST, uri, token, body).await
}

/// A DELETE sent with `token` as its bearer token, when there is one.
pub async fn delete_as(router: Router, uri: &str, token: Option<&str>) -> (StatusCode, Value) {
    send_as(router, Request::delete(uri), token, Body::empty()).await
}

async fn send_json(
    router: Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: &Value,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json");
    send_as(router, request, token, Body::from(body.to_string())).await
}

/// `request` with `body`, sent with `token` as its bearer token when there is one, answering its JSON (null if none).
async fn send_as(
    router: Router,
    mut request: axum::http::request::Builder,
    token: Option<&str>,
    body: Body,
) -> (StatusCode, Value) {
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let (status, body) = send(router, request.body(body).unwrap()).await;
    (status, serde_json::from_str(&body).unwrap_or(Value::Null))
}

/// A kind of write a save makes to a table.
pub enum Write {
    Insert,
    Update,
}

impl Write {
    fn sql(&self) -> &'static str {
        match self {
            Self::Insert => "INSERT",
            Self::Update => "UPDATE",
        }
    }
}

/// Makes every `write` to `table` fail, standing in for any part of a save going wrong.
pub async fn break_writes_to(db: &PgPool, write: Write, table: &str) {
    let event = write.sql();
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "CREATE FUNCTION fail() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'broken'; END $$;
         CREATE TRIGGER broken BEFORE {event} ON {table} FOR EACH ROW EXECUTE FUNCTION fail();"
    )))
    .execute(db)
    .await
    .unwrap();
}

/// A Revision as stored, with its Contributor's username.
#[derive(Debug, PartialEq, sqlx::FromRow)]
pub struct StoredRevision {
    pub record_type: String,
    pub record_id: Uuid,
    pub username: String,
    pub schema_version: i32,
    pub changes: Value,
    pub accepted: bool,
    pub accepted_by: Option<Uuid>,
    pub rejected: bool,
}

impl StoredRevision {
    /// A Revision of the Park `id` by `EDITOR`, accepted without review.
    pub fn accepted_editor_park(id: Uuid, changes: Value) -> Self {
        Self {
            username: EDITOR_USERNAME.to_owned(),
            ..Self::accepted_system_park(id, changes)
        }
    }

    /// A Revision of the Park `id` by the system Contributor, accepted without review.
    pub fn accepted_system_park(id: Uuid, changes: Value) -> Self {
        Self {
            record_type: "park".to_owned(),
            record_id: id,
            username: "system".to_owned(),
            schema_version: 1,
            changes,
            accepted: true,
            accepted_by: None,
            rejected: false,
        }
    }
}

/// Every Revision, oldest first.
pub async fn revisions(db: &PgPool) -> Vec<StoredRevision> {
    sqlx::query_as(
        "SELECT r.record_type::text, r.record_id, c.username, r.schema_version, r.changes,
             r.accepted_at IS NOT NULL AS accepted, r.accepted_by, r.rejected_at IS NOT NULL AS rejected
         FROM revision r JOIN contributor c ON c.id = r.contributor_id
         ORDER BY r.id",
    )
    .fetch_all(db)
    .await
    .unwrap()
}

/// Every Change Feed entry as its record type and ID, oldest first.
pub async fn feed_entries(db: &PgPool) -> Vec<(String, Uuid)> {
    sqlx::query_as("SELECT record_type::text, record_id FROM change ORDER BY id")
        .fetch_all(db)
        .await
        .unwrap()
}

/// `padb-api admin` as the maintainer runs it, against `db`: what it printed and whether it succeeded.
pub async fn run_admin_binary(db: &PgPool, args: &[&str]) -> (bool, String) {
    let name: String = sqlx::query_scalar("SELECT current_database()")
        .fetch_one(db)
        .await
        .unwrap();
    // The test database sits beside the one at `DATABASE_URL`, on the same server
    let server = std::env::var("DATABASE_URL").unwrap();
    let (server, _) = server.rsplit_once('/').unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_padb-api"))
        .arg("admin")
        .args(args)
        .env("DATABASE_URL", format!("{server}/{name}"))
        .output()
        .unwrap();
    let printed = if output.status.success() {
        output.stdout
    } else {
        output.stderr
    };
    (
        output.status.success(),
        String::from_utf8(printed).unwrap().trim_end().to_owned(),
    )
}
