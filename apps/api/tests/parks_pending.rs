//! Saves by a Contributor in review are Pending: kept as a Revision that changes nothing anyone else sees. See ADR 0012 and ADR 0013

mod common;

use axum::http::StatusCode;
use common::tokens::token;
use common::{
    StoredRevision, add_contributor_in_review, feed_entries, get_json, internal_router,
    patch_json_as, post_json, post_json_as, revisions,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// The Better Auth user of the Contributor in review, and their username.
const NEWCOMER: &str = "newcomer";
const NEWCOMER_USERNAME: &str = "newcomer";

fn new_park() -> Value {
    json!({
        "name_history": [{ "name": "Alton Towers" }],
        "country": "GB",
        "areas": [{ "name": "Forbidden Valley" }],
    })
}

/// A Park saved live by the editor, who has passed review, as the public API shows it.
async fn existing_park(db: &PgPool) -> Value {
    let (status, park) = post_json(common::editor_router(db).await, "/parks", &new_park()).await;
    assert_eq!(status, StatusCode::CREATED, "{park}");
    park
}

async fn newcomer(db: &PgPool) -> String {
    add_contributor_in_review(db, NEWCOMER, NEWCOMER_USERNAME).await;
    token(NEWCOMER)
}

async fn public(db: &PgPool, uri: &str) -> (StatusCode, Value) {
    get_json(padb_api::public_router(db.clone()), uri).await
}

/// Every table a live save writes to, but `revision`, with how many rows each has.
async fn record_rows(db: &PgPool) -> Vec<(String, i64)> {
    let mut counts = Vec::new();
    for table in [
        "park",
        "park_status_history",
        "park_name_history",
        "area",
        "change",
    ] {
        let count: i64 =
            sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
                .fetch_one(db)
                .await
                .unwrap();
        counts.push((table.to_owned(), count));
    }
    counts
}

/// Asserts `body` is the `202` a Pending save answers, returning the Revision's ID.
fn pending_answer(status: StatusCode, body: &Value) -> Uuid {
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    assert_eq!(body["state"], "pending", "{body}");
    assert_eq!(body.as_object().unwrap().len(), 2, "{body}");
    Uuid::parse_str(body["id"].as_str().unwrap()).unwrap()
}

#[sqlx::test]
async fn a_creation_in_review_writes_only_its_revision(db: PgPool) {
    let token = newcomer(&db).await;
    let before = record_rows(&db).await;

    let (status, body) = post_json_as(
        internal_router(db.clone()),
        "/parks",
        Some(&token),
        &new_park(),
    )
    .await;

    let revision = pending_answer(status, &body);
    assert_eq!(record_rows(&db).await, before);
    let stored = revisions(&db).await;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].username, NEWCOMER_USERNAME);
    assert!(
        !stored[0].accepted && !stored[0].rejected,
        "{:?}",
        stored[0]
    );
    let id: Uuid = sqlx::query_scalar("SELECT id FROM revision")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(id, revision);
}

#[sqlx::test]
async fn a_pending_creation_holds_its_park_and_area_ids_which_are_not_found(db: PgPool) {
    let token = newcomer(&db).await;
    let (status, body) = post_json_as(
        internal_router(db.clone()),
        "/parks",
        Some(&token),
        &new_park(),
    )
    .await;
    pending_answer(status, &body);

    let stored = revisions(&db).await.remove(0);
    let park_id = stored.record_id;
    assert_eq!(park_id.get_version_num(), 7);
    let added = &stored.changes["areas"]["added"];
    assert_eq!(added[0]["name"], "Forbidden Valley", "{added}");
    let area_id = Uuid::parse_str(added[0]["id"].as_str().unwrap()).unwrap();
    assert_eq!(area_id.get_version_num(), 7);
    assert_eq!(stored.changes["name"]["to"], "Alton Towers");

    let (status, _) = public(&db, &format!("/v1/parks/{park_id}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, list) = public(&db, "/v1/parks").await;
    assert_eq!(list["parks"], json!([]));
    // Not even its author may edit it until it's Accepted
    let (status, _) = patch_json_as(
        internal_router(db.clone()),
        &format!("/parks/{park_id}"),
        Some(&token),
        &json!({ "country": "IE" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = common::patch_json(
        common::editor_router(&db).await,
        &format!("/parks/{park_id}"),
        &json!({ "country": "IE" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn an_update_in_review_leaves_the_public_park_and_list_as_they_were(db: PgPool) {
    let park = existing_park(&db).await;
    let id = park["id"].as_str().unwrap();
    let token = newcomer(&db).await;
    let (_, list_before) = public(&db, "/v1/parks").await;
    let rows_before = record_rows(&db).await;

    let (status, body) = patch_json_as(
        internal_router(db.clone()),
        &format!("/parks/{id}"),
        Some(&token),
        &json!({
            "country": "IE",
            "name_history": [{ "name": "Alton Towers Resort" }],
            "areas": [{ "name": "X-Sector" }],
        }),
    )
    .await;

    pending_answer(status, &body);
    assert_eq!(public(&db, &format!("/v1/parks/{id}")).await.1, park);
    assert_eq!(public(&db, "/v1/parks").await.1, list_before);
    assert_eq!(record_rows(&db).await, rows_before);
    assert_eq!(feed_entries(&db).await.len(), 1, "only the creation's");
}

#[sqlx::test]
async fn a_pending_update_holds_its_changes_against_the_accepted_park(db: PgPool) {
    let park = existing_park(&db).await;
    let id = park["id"].as_str().unwrap();
    let kept_area = park["areas"][0]["id"].clone();
    let token = newcomer(&db).await;

    let (status, body) = patch_json_as(
        internal_router(db.clone()),
        &format!("/parks/{id}"),
        Some(&token),
        &json!({ "country": "IE", "areas": [{ "id": kept_area, "name": "Forbidden Valley" }, { "name": "X-Sector" }] }),
    )
    .await;
    pending_answer(status, &body);

    let stored = revisions(&db).await.remove(1);
    assert_eq!(stored.username, NEWCOMER_USERNAME);
    assert_eq!(stored.record_id.to_string(), id);
    assert!(!stored.accepted && !stored.rejected);
    assert_eq!(
        stored.changes["country"],
        json!({ "from": "GB", "to": "IE" })
    );
    let added = &stored.changes["areas"]["added"];
    assert_eq!(added.as_array().unwrap().len(), 1, "{added}");
    assert_eq!(added[0]["name"], "X-Sector");
    assert!(Uuid::parse_str(added[0]["id"].as_str().unwrap()).is_ok());
}

#[sqlx::test]
async fn a_pending_save_is_validated_in_full(db: PgPool) {
    let park = existing_park(&db).await;
    let id = park["id"].as_str().unwrap();
    let token = newcomer(&db).await;
    let before = revisions(&db).await.len();

    for body in [
        // Changes nothing, against the accepted Park
        json!({ "country": "GB" }),
        json!({}),
        json!({ "name_history": [{ "name": "   " }] }),
        json!({ "areas": [{ "id": Uuid::now_v7(), "name": "Nowhere" }] }),
        json!({ "status_history": [{ "status": "operating", "began": "1980-13" }] }),
    ] {
        let (status, error) = patch_json_as(
            internal_router(db.clone()),
            &format!("/parks/{id}"),
            Some(&token),
            &body,
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}: {error}");
        assert!(error["error"].is_string(), "{body}");
    }
    let (status, _) = post_json_as(
        internal_router(db.clone()),
        "/parks",
        Some(&token),
        &json!({ "name_history": [{ "name": "Somewhere" }], "country": "XX" }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        revisions(&db).await.len(),
        before,
        "a refused save wrote a Revision"
    );
}

#[sqlx::test]
async fn saves_by_contributors_past_review_and_the_system_go_live(db: PgPool) {
    // The editor has passed review: their Area changes go live too, with no rule keeping them Pending
    let park = existing_park(&db).await;
    let id = park["id"].as_str().unwrap();
    let (status, updated) = common::patch_json(
        common::editor_router(&db).await,
        &format!("/parks/{id}"),
        &json!({ "areas": [{ "name": "X-Sector" }] }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    let (_, read) = public(&db, &format!("/v1/parks/{id}")).await;
    assert_eq!(read["areas"][0]["name"], "X-Sector");

    let system = padb_api::system::run(
        &db,
        &common::args(&["update-park", id]),
        &json!({ "areas": [] }).to_string(),
    )
    .await
    .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&system).unwrap()["areas"],
        json!([])
    );

    let id = Uuid::parse_str(id).unwrap();
    let stored = revisions(&db).await;
    assert_eq!(stored.len(), 3);
    for revision in &stored {
        assert_eq!(
            (revision.accepted, revision.accepted_by, revision.rejected),
            (true, None, false),
            "{revision:?}"
        );
    }
    assert_eq!(
        stored[2],
        StoredRevision::accepted_system_park(
            id,
            json!({ "areas": { "removed": [{ "id": read["areas"][0]["id"], "name": "X-Sector" }] } })
        )
    );
}
