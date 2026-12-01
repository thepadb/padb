//! Who may save a Park over HTTP, who the save is recorded against, and the system Contributor's saves from the command line. See ADR 0013 and ADR 0014

mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::tokens::{Token, token};
use common::{
    StoredRevision, add_contributor, editor_router, internal_router, patch_json_as, post_json,
    post_json_as, revisions, send,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn new_park() -> Value {
    json!({ "name_history": [{ "name": "Alton Towers" }], "country": "GB" })
}

/// A Park saved by the editor, returning its ID.
async fn existing_park(db: &PgPool) -> String {
    let (status, park) = post_json(editor_router(db).await, "/parks", &new_park()).await;
    assert_eq!(status, StatusCode::CREATED);
    park["id"].as_str().unwrap().to_owned()
}

/// What creating a Park and updating `id` answer when sent with `token`.
async fn both_saves(db: &PgPool, id: &str, token: Option<&str>) -> [(StatusCode, Value); 2] {
    [
        post_json_as(internal_router(db.clone()), "/parks", token, &new_park()).await,
        patch_json_as(
            internal_router(db.clone()),
            &format!("/parks/{id}"),
            token,
            &json!({ "country": "IE" }),
        )
        .await,
    ]
}

async fn assert_refused(db: &PgPool, token: Option<&str>, status: StatusCode, code: Option<&str>) {
    let id = existing_park(db).await;
    let before = revisions(db).await.len();
    for (answered, body) in both_saves(db, &id, token).await {
        assert_eq!(answered, status, "{body}");
        assert_eq!(body["code"].as_str(), code, "{body}");
        assert!(body["error"].is_string(), "{body}");
    }
    assert_eq!(
        revisions(db).await.len(),
        before,
        "a refused save wrote a Revision"
    );
}

#[sqlx::test]
async fn saves_without_a_token_are_unauthorised(db: PgPool) {
    assert_refused(&db, None, StatusCode::UNAUTHORIZED, None).await;
}

#[sqlx::test]
async fn saves_with_a_bad_token_are_unauthorised(db: PgPool) {
    let bad = [
        Token {
            expires_in: -60,
            ..Token::for_user(common::EDITOR)
        },
        Token {
            other_key: true,
            ..Token::for_user(common::EDITOR)
        },
        Token {
            audience: "someone-else",
            ..Token::for_user(common::EDITOR)
        },
    ];
    for token in bad {
        assert_refused(&db, Some(&token.sign()), StatusCode::UNAUTHORIZED, None).await;
    }
}

#[sqlx::test]
async fn someone_with_no_contributor_is_forbidden(db: PgPool) {
    let token = token("never-onboarded");
    assert_refused(
        &db,
        Some(&token),
        StatusCode::FORBIDDEN,
        Some("no_contributor"),
    )
    .await;
}

#[sqlx::test]
async fn a_contributor_who_never_accepted_terms_is_forbidden(db: PgPool) {
    // As made before onboarding existed
    sqlx::query("INSERT INTO contributor (auth_user_id, username) VALUES ('early', 'early')")
        .execute(&db)
        .await
        .unwrap();
    assert_refused(
        &db,
        Some(&token("early")),
        StatusCode::FORBIDDEN,
        Some("no_contributor"),
    )
    .await;
}

#[sqlx::test]
async fn a_contributor_on_old_terms_is_forbidden(db: PgPool) {
    add_contributor(&db, "lapsed", "lapsed").await;
    sqlx::query("UPDATE contributor SET terms_version = '2000-01-01' WHERE username = 'lapsed'")
        .execute(&db)
        .await
        .unwrap();
    let token = token("lapsed");
    assert_refused(
        &db,
        Some(&token),
        StatusCode::FORBIDDEN,
        Some("terms_outdated"),
    )
    .await;
}

#[sqlx::test]
async fn a_banned_contributor_is_forbidden(db: PgPool) {
    add_contributor(&db, "vandal", "vandal").await;
    sqlx::query("UPDATE contributor SET banned_at = now() WHERE username = 'vandal'")
        .execute(&db)
        .await
        .unwrap();
    let token = token("vandal");
    assert_refused(&db, Some(&token), StatusCode::FORBIDDEN, Some("banned")).await;
}

/// No token can stand for the system Contributor, which has no Better Auth user.
#[sqlx::test]
async fn no_token_saves_as_the_system_contributor(db: PgPool) {
    for user in ["system", ""] {
        let token = token(user);
        assert_refused(
            &db,
            Some(&token),
            StatusCode::FORBIDDEN,
            Some("no_contributor"),
        )
        .await;
    }
}

#[sqlx::test]
async fn saves_are_recorded_against_the_callers_contributor(db: PgPool) {
    let id = existing_park(&db).await;
    add_contributor(&db, "fixer", "fixer").await;
    let (status, _) = patch_json_as(
        internal_router(db.clone()),
        &format!("/parks/{id}"),
        Some(&token("fixer")),
        &json!({ "country": "IE" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let id = Uuid::parse_str(&id).unwrap();
    assert_eq!(
        revisions(&db).await,
        vec![
            StoredRevision::accepted_editor_park(
                id,
                json!({
                    "name": { "from": null, "to": "Alton Towers" },
                    "country": { "from": null, "to": "GB" },
                    "name_history": { "added": [{ "name": "Alton Towers", "first_used": null, "position": 0 }] },
                }),
            ),
            StoredRevision {
                username: "fixer".to_owned(),
                ..StoredRevision::accepted_system_park(
                    id,
                    json!({ "country": { "from": "GB", "to": "IE" } })
                )
            },
        ]
    );
}

/// Every route the internal API documents refuses a request without a token, so none is left open by mistake.
#[sqlx::test]
async fn no_internal_route_accepts_a_request_without_a_token(db: PgPool) {
    let spec = serde_json::to_value(padb_api::internal_openapi()).unwrap();
    let paths = spec["paths"].as_object().unwrap();
    assert!(!paths.is_empty());
    for (path, operations) in paths {
        let uri = path.replace("{id}", &Uuid::now_v7().to_string());
        for method in operations.as_object().unwrap().keys() {
            let request = Request::builder()
                .method(Method::from_bytes(method.to_uppercase().as_bytes()).unwrap())
                .uri(&uri)
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap();
            let (status, _) = send(internal_router(db.clone()), request).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {path}");
        }
    }
}

async fn system(db: &PgPool, args: &[&str], input: &Value) -> Result<Value, String> {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    padb_api::system::run(db, &args, &input.to_string())
        .await
        .map(|saved| serde_json::from_str(&saved).unwrap())
}

#[sqlx::test]
async fn the_system_contributor_saves_from_the_command_line(db: PgPool) {
    let created = system(&db, &["create-park"], &new_park()).await.unwrap();
    let id = created["id"].as_str().unwrap();
    let updated = system(&db, &["update-park", id], &json!({ "country": "IE" }))
        .await
        .unwrap();
    assert_eq!(updated["country"], "IE");

    let id = Uuid::parse_str(id).unwrap();
    assert_eq!(
        revisions(&db).await,
        vec![
            StoredRevision::accepted_system_park(
                id,
                json!({
                    "name": { "from": null, "to": "Alton Towers" },
                    "country": { "from": null, "to": "GB" },
                    "name_history": { "added": [{ "name": "Alton Towers", "first_used": null, "position": 0 }] },
                }),
            ),
            StoredRevision::accepted_system_park(
                id,
                json!({ "country": { "from": "GB", "to": "IE" } })
            ),
        ]
    );
}

#[sqlx::test]
async fn the_command_line_creates_many_parks_at_once(db: PgPool) {
    let blackpool =
        json!({ "name_history": [{ "name": "Blackpool Pleasure Beach" }], "country": "GB" });
    let saved = system(&db, &["create-park"], &json!([new_park(), blackpool]))
        .await
        .unwrap();
    let names: Vec<&str> = saved
        .as_array()
        .unwrap()
        .iter()
        .map(|park| park["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Alton Towers", "Blackpool Pleasure Beach"]);
    let authors: Vec<String> = revisions(&db)
        .await
        .into_iter()
        .map(|revision| revision.username)
        .collect();
    assert_eq!(authors, ["system", "system"]);
}

#[sqlx::test]
async fn many_parks_are_saved_until_one_is_refused(db: PgPool) {
    // Read whole before any is saved, so one that can't be read saves none
    let unreadable = json!({ "name_history": [{ "name": "Nowhere" }], "country": "XX" });
    let refused = system(&db, &["create-park"], &json!([new_park(), unreadable]))
        .await
        .unwrap_err();
    // Where in the input, too, for long imports
    assert!(
        refused.starts_with(
            r#"[1].country: "XX" is not an ISO 3166-1 alpha-2 country code at line 1"#
        ),
        "{refused}"
    );
    assert!(revisions(&db).await.is_empty());

    // A new Park's Areas can't have IDs yet, which only saving finds
    let with_area_id = json!({
        "name_history": [{ "name": "Somewhere" }],
        "country": "GB",
        "areas": [{ "id": Uuid::now_v7(), "name": "Forbidden Valley" }],
    });
    let refused = system(
        &db,
        &["create-park"],
        &json!([new_park(), with_area_id, new_park()]),
    )
    .await
    .unwrap_err();
    assert!(refused.starts_with("[1]: Area "), "{refused}");
    assert_eq!(revisions(&db).await.len(), 1);
}

#[sqlx::test]
async fn the_command_line_explains_what_it_refuses(db: PgPool) {
    let unknown = system(&db, &["delete-park"], &json!({})).await.unwrap_err();
    assert!(unknown.contains("create-park"), "{unknown}");

    let bad_id = system(&db, &["update-park", "nope"], &json!({}))
        .await
        .unwrap_err();
    assert_eq!(bad_id, "\"nope\" is not a Park ID");

    let invalid = system(
        &db,
        &["create-park"],
        &json!({ "name_history": [{ "name": " " }], "country": "GB" }),
    )
    .await
    .unwrap_err();
    assert!(invalid.starts_with("name_history"), "{invalid}");

    let missing = system(
        &db,
        &["update-park", &Uuid::now_v7().to_string()],
        &json!({ "country": "IE" }),
    )
    .await
    .unwrap_err();
    assert_eq!(missing, "Park not found");
    assert!(revisions(&db).await.is_empty());
}
