//! A Contributor's own Revisions, from `GET /contributors/me/revisions`. See ADR 0012

mod common;

use axum::http::StatusCode;
use common::tokens::token;
use common::{
    add_contributor, add_contributor_in_review, get_json_as, internal_router, patch_json_as,
    post_json_as,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn mine(db: &PgPool, user: &str, query: &str) -> (StatusCode, Value) {
    get_json_as(
        internal_router(db.clone()),
        &format!("/contributors/me/revisions{query}"),
        Some(&token(user)),
    )
    .await
}

/// Creates a Park named `name` as `user`, returning the Park's ID whether it went live or is Pending.
async fn create(db: &PgPool, user: &str, name: &str) -> Uuid {
    let (status, body) = post_json_as(
        internal_router(db.clone()),
        "/parks",
        Some(&token(user)),
        &json!({ "name_history": [{ "name": name }], "country": "GB" }),
    )
    .await;
    match status {
        StatusCode::CREATED => Uuid::parse_str(body["id"].as_str().unwrap()).unwrap(),
        StatusCode::ACCEPTED => sqlx::query_scalar("SELECT record_id FROM revision WHERE id = $1")
            .bind(Uuid::parse_str(body["id"].as_str().unwrap()).unwrap())
            .fetch_one(db)
            .await
            .unwrap(),
        _ => panic!("{status}: {body}"),
    }
}

async fn update(db: &PgPool, user: &str, park: Uuid, body: Value) -> StatusCode {
    patch_json_as(
        internal_router(db.clone()),
        &format!("/parks/{park}"),
        Some(&token(user)),
        &body,
    )
    .await
    .0
}

/// The `(record name, state)` of each Revision on a page.
fn listed(page: &Value) -> Vec<(String, String)> {
    page["revisions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|revision| {
            (
                revision["record"]["name"].as_str().unwrap_or("").to_owned(),
                revision["state"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[sqlx::test]
async fn lists_only_the_callers_revisions_newest_first(db: PgPool) {
    add_contributor_in_review(&db, "newcomer", "newcomer").await;
    add_contributor(&db, "regular", "regular").await;
    let live = create(&db, "regular", "Alton Towers").await;
    create(&db, "regular", "Thorpe Park").await;
    let pending = create(&db, "newcomer", "Paultons Park").await;
    assert_eq!(
        update(&db, "newcomer", live, json!({ "country": "IE" })).await,
        StatusCode::ACCEPTED
    );

    let (status, page) = mine(&db, "newcomer", "").await;
    assert_eq!(status, StatusCode::OK, "{page}");
    // The Pending creation is named from its Revision, as it has no Park yet
    assert_eq!(
        listed(&page),
        [
            ("Alton Towers".to_owned(), "pending".to_owned()),
            ("Paultons Park".to_owned(), "pending".to_owned()),
        ]
    );
    let newest = &page["revisions"][0];
    assert_eq!(newest["record"]["type"], "park");
    assert_eq!(newest["record"]["id"], live.to_string());
    // The shape the public lists share
    assert_eq!(newest["author"], "newcomer");
    assert_eq!(newest["withdrawn"], false);
    assert_eq!(newest["rejected_reason"], Value::Null);
    assert_eq!(newest["superseded_fields"], json!([]));
    assert!(newest["created_at"].is_string(), "{newest}");
    assert_eq!(page["revisions"][1]["record"]["id"], pending.to_string());
    assert_eq!(page["next"], Value::Null);

    let (_, page) = mine(&db, "regular", "").await;
    assert_eq!(
        listed(&page),
        [
            ("Thorpe Park".to_owned(), "accepted".to_owned()),
            ("Alton Towers".to_owned(), "accepted".to_owned()),
        ]
    );
}

#[sqlx::test]
async fn shows_each_state_with_its_reason_and_superseded_fields(db: PgPool) {
    add_contributor_in_review(&db, "newcomer", "newcomer").await;
    let rejected = create(&db, "newcomer", "Rejected Park").await;
    let accepted = create(&db, "newcomer", "Accepted Park").await;
    // As review will, until it has routes of its own
    sqlx::query(
        "UPDATE revision SET rejected_by = contributor_id, rejected_at = now(), rejected_reason = 'A duplicate'
         WHERE record_id = $1",
    )
    .bind(rejected)
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE revision SET accepted_by = '00000000-0000-7000-8000-000000000001', accepted_at = now(),
             superseded_fields = '{country}'
         WHERE record_id = $1",
    )
    .bind(accepted)
    .execute(&db)
    .await
    .unwrap();

    let (_, page) = mine(&db, "newcomer", "").await;
    assert_eq!(
        listed(&page),
        [
            ("Accepted Park".to_owned(), "accepted".to_owned()),
            ("Rejected Park".to_owned(), "rejected".to_owned()),
        ]
    );
    assert_eq!(
        page["revisions"][0]["superseded_fields"],
        json!(["country"])
    );
    assert_eq!(page["revisions"][1]["rejected_reason"], "A duplicate");
    // Rejected by its own Contributor while Pending
    assert_eq!(page["revisions"][1]["withdrawn"], true);
    assert_eq!(page["revisions"][0]["withdrawn"], false);
}

#[sqlx::test]
async fn filters_by_record_and_by_state(db: PgPool) {
    add_contributor(&db, "regular", "regular").await;
    add_contributor_in_review(&db, "newcomer", "newcomer").await;
    let park = create(&db, "regular", "Alton Towers").await;
    let other = create(&db, "regular", "Thorpe Park").await;
    create(&db, "newcomer", "Paultons Park").await;
    for country in ["IE", "FR"] {
        update(&db, "newcomer", park, json!({ "country": country })).await;
    }
    update(&db, "newcomer", other, json!({ "country": "IE" })).await;

    let (_, page) = mine(&db, "newcomer", &format!("?record_id={park}")).await;
    assert_eq!(page["revisions"].as_array().unwrap().len(), 2, "{page}");
    assert!(
        page["revisions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|revision| revision["record"]["id"] == park.to_string())
    );

    let (_, page) = mine(&db, "regular", "?state=pending").await;
    assert_eq!(page["revisions"], json!([]));
    let (_, page) = mine(&db, "regular", &format!("?state=accepted&record_id={park}")).await;
    assert_eq!(
        listed(&page),
        [("Alton Towers".to_owned(), "accepted".to_owned())]
    );
}

#[sqlx::test]
async fn pages_by_cursor(db: PgPool) {
    add_contributor(&db, "regular", "regular").await;
    for name in ["One", "Two", "Three"] {
        create(&db, "regular", name).await;
    }

    let (_, first) = mine(&db, "regular", "?limit=2").await;
    assert_eq!(
        listed(&first),
        [
            ("Three".to_owned(), "accepted".to_owned()),
            ("Two".to_owned(), "accepted".to_owned())
        ]
    );
    let next = first["next"].as_str().unwrap();
    let (_, second) = mine(&db, "regular", &format!("?limit=2&after={next}")).await;
    assert_eq!(listed(&second), [("One".to_owned(), "accepted".to_owned())]);
    assert_eq!(second["next"], Value::Null);
}

#[sqlx::test]
async fn refuses_what_it_cannot_read(db: PgPool) {
    add_contributor(&db, "regular", "regular").await;
    for query in [
        "?limit=0",
        "?limit=101",
        "?after=nope",
        "?record_id=nope",
        "?state=withdrawn",
    ] {
        let (status, body) = mine(&db, "regular", query).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}: {body}");
        assert!(body["error"].is_string(), "{query}");
    }
    // The largest limit the docs state
    assert_eq!(mine(&db, "regular", "?limit=100").await.0, StatusCode::OK);
}

#[sqlx::test]
async fn needs_an_onboarded_contributor(db: PgPool) {
    let (status, _) = get_json_as(
        internal_router(db.clone()),
        "/contributors/me/revisions",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, body) = mine(&db, "never-onboarded", "").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "no_contributor");
}
