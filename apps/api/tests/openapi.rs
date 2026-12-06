//! The API serves its OpenAPI docs, listing public routes only. See ADR 0014

mod common;

use axum::http::StatusCode;
use common::{get, get_json};
use serde_json::Value;
use sqlx::PgPool;

/// Every operation in an OpenAPI document, as `METHOD /path`, sorted.
fn operations(spec: &Value) -> Vec<String> {
    let mut operations: Vec<String> = spec["paths"]
        .as_object()
        .unwrap()
        .iter()
        .flat_map(|(path, item)| {
            item.as_object()
                .unwrap()
                .keys()
                .map(move |method| format!("{} {path}", method.to_uppercase()))
        })
        .collect();
    operations.sort();
    operations
}

#[sqlx::test]
async fn spec_lists_only_public_routes(db: PgPool) {
    let (status, spec) = get_json(padb_api::public_router(db), "/openapi.json").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        operations(&spec),
        vec![
            "GET /v1/contributors/{username}",
            "GET /v1/contributors/{username}/revisions",
            "GET /v1/parks",
            "GET /v1/parks/{id}",
            "GET /v1/parks/{id}/revisions"
        ]
    );
}

#[test]
fn internal_spec_lists_only_internal_routes() {
    let spec = serde_json::to_value(padb_api::internal_openapi()).unwrap();
    assert_eq!(
        operations(&spec),
        vec![
            "DELETE /contributors/me",
            "GET /contributors/me",
            "GET /contributors/me/revisions",
            "GET /contributors/{username}/moderation",
            "GET /revisions",
            "PATCH /contributors/me",
            "PATCH /parks/{id}",
            "POST /contributors",
            "POST /contributors/me/terms",
            "POST /contributors/{username}/ban",
            "POST /contributors/{username}/demote",
            "POST /contributors/{username}/promote",
            "POST /contributors/{username}/role",
            "POST /contributors/{username}/unban",
            "POST /parks",
            "POST /revisions/{id}/accept",
            "POST /revisions/{id}/reject"
        ]
    );
}

#[test]
fn internal_spec_says_contributor_routes_need_a_token() {
    let spec = serde_json::to_value(padb_api::internal_openapi()).unwrap();
    assert_eq!(
        spec["components"]["securitySchemes"]["bearer"]["scheme"],
        "bearer"
    );
    for (path, method) in [
        ("/contributors", "post"),
        ("/contributors/me", "get"),
        ("/contributors/me", "patch"),
        ("/contributors/me", "delete"),
        ("/contributors/me/terms", "post"),
        ("/contributors/me/revisions", "get"),
        ("/contributors/{username}/promote", "post"),
        ("/contributors/{username}/demote", "post"),
        ("/contributors/{username}/ban", "post"),
        ("/contributors/{username}/unban", "post"),
        ("/contributors/{username}/moderation", "get"),
        ("/revisions", "get"),
        ("/revisions/{id}/accept", "post"),
    ] {
        assert_eq!(
            spec["paths"][path][method]["security"],
            serde_json::json!([{ "bearer": [] }]),
            "{method} {path}"
        );
    }
}

#[test]
fn internal_spec_describes_what_a_save_sends() {
    let spec = serde_json::to_value(padb_api::internal_openapi()).unwrap();
    let schemas = &spec["components"]["schemas"];
    assert_eq!(
        schemas["NewPark"]["required"],
        serde_json::json!(["country", "name_history"])
    );
    assert!(schemas["ParkUpdate"]["properties"]["name_history"].is_object());
    assert!(schemas["Park"].is_object());
    // A Contributor in review's save is Pending, so answered with its Revision. See ADR 0013
    for (path, method) in [("/parks", "post"), ("/parks/{id}", "patch")] {
        assert_eq!(
            spec["paths"][path][method]["responses"]["202"]["content"]["application/json"]["schema"]
                ["$ref"],
            "#/components/schemas/PendingRevision",
            "{method} {path}"
        );
    }
}

#[sqlx::test]
async fn neither_port_serves_the_internal_spec(db: PgPool) {
    for path in [
        "/openapi.json",
        "/internal/openapi.json",
        "/internal-openapi.json",
    ] {
        let (_, spec) = get(padb_api::public_router(db.clone()), path).await;
        for internal in ["\"/parks\"", "\"/contributors\"", "\"/contributors/me\""] {
            assert!(
                !spec.contains(internal),
                "public {path} documents the internal {internal}"
            );
        }
        let (status, _) = get(common::internal_router(db.clone()), path).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "internal {path}");
    }
}

#[sqlx::test]
async fn docs_page_is_served(db: PgPool) {
    let (status, html) = get(padb_api::public_router(db), "/docs").await;
    assert_eq!(status, StatusCode::OK);
    assert!(html.contains("<html"));
}

#[sqlx::test]
async fn internal_router_serves_no_docs(db: PgPool) {
    let (status, _) = get(common::internal_router(db), "/openapi.json").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
