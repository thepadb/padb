//! An Admin Delete, `padb-api admin delete park <id> --as <username>`: the Park is Removed as a Rejected creation would
//! be, and the content of every Revision of it is erased, leaving bare rows recording who erased them and when. Only
//! from the CLI, never over HTTP. See ADR 0003 and ADR 0012

mod common;

use axum::http::StatusCode;
use common::review::*;
use common::run_admin_binary;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Deletes the Park `park` as the Contributor `admin`.
async fn delete(db: &PgPool, park: Uuid, admin: &str) -> Result<String, String> {
    padb_api::admin::run(
        db,
        &common::args(&["delete", "park", &park.to_string(), "--as", admin]),
    )
    .await
}

/// A live Park by the editor, then a live update by the Trusted Contributor, a Pending one by the newcomer, and one by
/// the newcomer Rejected with a reason; returns the Park's ID and its creation's ID.
async fn edited_park(db: &PgPool) -> (Uuid, Uuid) {
    let park = id_of(&live_park(db, alton_towers()).await);
    let creation = id_of(&revisions_of(db, EDITOR).await[0]);
    let (status, body) = update_as(db, TRUSTED, park, json!({ "country": "IE" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rejected = pending_update(db, park, json!({ "country": "FR" })).await;
    let (status, body) = reject_as(db, MODERATOR, rejected, json!({ "reason": "Spam" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    pending_update(db, park, json!({ "country": "DE" })).await;
    (park, creation)
}

/// A Revision of a Park as stored, with what a Delete erases and records.
#[derive(Debug, PartialEq, sqlx::FromRow)]
struct Stored {
    id: Uuid,
    changes: Value,
    rejected_reason: Option<String>,
    rejected_by: Option<String>,
    erased_by: Option<String>,
    erased: bool,
}

/// Every Revision of the Park `park`, oldest first, with Contributors by username.
async fn revisions_of_park(db: &PgPool, park: Uuid) -> Vec<Stored> {
    sqlx::query_as(
        "SELECT r.id, r.changes, r.rejected_reason, rejecter.username AS rejected_by,
             eraser.username AS erased_by, r.erased_at IS NOT NULL AS erased
         FROM revision r
         LEFT JOIN contributor rejecter ON rejecter.id = r.rejected_by
         LEFT JOIN contributor eraser ON eraser.id = r.erased_by
         WHERE r.record_type = 'park' AND r.record_id = $1
         ORDER BY r.id",
    )
    .bind(park)
    .fetch_all(db)
    .await
    .unwrap()
}

/// Asserts every Revision of `park`, of which there are `count`, is erased by `admin`.
async fn assert_erased(db: &PgPool, park: Uuid, count: usize, admin: &str) {
    let revisions = revisions_of_park(db, park).await;
    assert_eq!(revisions.len(), count, "{revisions:?}");
    for revision in revisions {
        assert_eq!(revision.changes, json!({}), "{revision:?}");
        assert_eq!(revision.rejected_reason, None, "{revision:?}");
        assert_eq!(revision.erased_by.as_deref(), Some(admin), "{revision:?}");
        assert!(revision.erased, "{revision:?}");
    }
}

#[sqlx::test]
async fn deleting_a_park_removes_it_and_erases_its_revisions(db: PgPool) {
    cast(&db).await;
    let (park, creation) = edited_park(&db).await;
    let feed_before = common::feed_entries(&db).await.len();

    let said = delete(&db, park, ADMIN).await.unwrap();

    assert_eq!(said, format!("Park {park} is Deleted"));
    // Removed as a Rejected creation would be: gone, with a Change Feed entry
    let (status, body) = public_park(&db, park).await;
    assert_eq!(status, StatusCode::GONE, "{body}");
    assert!(body["removed_at"].is_string(), "{body}");
    let feed = common::feed_entries(&db).await;
    assert_eq!(feed.len(), feed_before + 1);
    assert_eq!(feed.last().unwrap(), &("park".to_owned(), park));
    let revisions = revisions_of_park(&db, park).await;
    assert_eq!(revisions[0].id, creation);
    assert_eq!(revisions[0].rejected_by.as_deref(), Some(ADMIN));
    // Its Pending Revision is Rejected with it, by the Admin. See ADR 0012
    assert_eq!(revisions[3].rejected_by.as_deref(), Some(ADMIN));
    let other = id_of(&live_park(&db, alton_towers()).await);
    pending_update(&db, other, json!({ "country": "IE" })).await;
    let (_, queue) = queue_as(&db, MODERATOR).await;
    // Only the other Park's is left in the queue, and only the Rejection for spam counts
    let listed: Vec<&str> = queue["revisions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|revision| revision["record"]["id"].as_str().unwrap())
        .collect();
    assert_eq!(listed, [other.to_string()], "{queue}");
    assert_eq!(
        queue["revisions"][0]["contributor"]["rejected"], 1,
        "{queue}"
    );
    assert_erased(&db, park, 4, ADMIN).await;
}

/// Nothing in an erased Revision can be reviewed, so the Pending and Recent lists leave out the Park's; the Rejected
/// list shows its Rejected ones as Deleted. See ADR 0003
#[sqlx::test]
async fn review_lists_leave_out_erased_pending_and_accepted_revisions(db: PgPool) {
    cast(&db).await;
    let (park, _) = edited_park(&db).await;
    // Another Park's, which stay listed
    let other = id_of(&live_park(&db, alton_towers()).await);
    pending_update(&db, other, json!({ "country": "IE" })).await;

    delete(&db, park, ADMIN).await.unwrap();

    for state in ["pending", "accepted"] {
        let (status, page) = common::get_json_as(
            common::internal_router(db.clone()),
            &format!("/revisions?state={state}"),
            Some(&common::tokens::token(MODERATOR)),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{page}");
        let records: Vec<&str> = page["revisions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|revision| revision["record"]["id"].as_str().unwrap())
            .collect();
        assert_eq!(records, [other.to_string()], "{state}: {page}");
    }
}

/// A Park already Removed keeps its Removal, and when it was, and has its Revisions erased.
#[sqlx::test]
async fn deleting_a_removed_park_keeps_its_removal(db: PgPool) {
    cast(&db).await;
    let (park, creation) = edited_park(&db).await;
    let (status, body) = reject_as(&db, MODERATOR, creation, json!({ "reason": "Spam" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, removed) = public_park(&db, park).await;
    let feed_before = common::feed_entries(&db).await.len();

    delete(&db, park, ADMIN).await.unwrap();

    assert_eq!(public_park(&db, park).await, (StatusCode::GONE, removed));
    assert_eq!(common::feed_entries(&db).await.len(), feed_before);
    let revisions = revisions_of_park(&db, park).await;
    assert_eq!(revisions[0].rejected_by.as_deref(), Some(MODERATOR));
    assert_erased(&db, park, 4, ADMIN).await;
}

/// A Pending creation is Rejected, never applied, so its ID was never public and still answers `404`.
#[sqlx::test]
async fn deleting_a_pending_park_rejects_it(db: PgPool) {
    cast(&db).await;
    let (status, pending) = create_as(&db, NEWCOMER, alton_towers()).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{pending}");
    let park: Uuid = sqlx::query_scalar("SELECT record_id FROM revision WHERE id = $1")
        .bind(id_of(&pending))
        .fetch_one(&db)
        .await
        .unwrap();

    delete(&db, park, ADMIN).await.unwrap();

    assert_eq!(public_park(&db, park).await.0, StatusCode::NOT_FOUND);
    assert_eq!(revisions_of(&db, NEWCOMER).await[0]["state"], "rejected");
    assert_erased(&db, park, 1, ADMIN).await;
}

/// Deleting again erases nothing new, and keeps who first erased it and when.
#[sqlx::test]
async fn deleting_twice_keeps_the_first_erasure(db: PgPool) {
    cast(&db).await;
    let (park, _) = edited_park(&db).await;
    delete(&db, park, ADMIN).await.unwrap();
    add_admin(&db, "admin_2").await;
    let first = erasure_times(&db, park).await;

    delete(&db, park, "admin_2").await.unwrap();

    assert_erased(&db, park, 4, ADMIN).await;
    assert_eq!(erasure_times(&db, park).await, first);
}

/// Makes another Admin, `username`.
async fn add_admin(db: &PgPool, username: &str) {
    let id = common::add_contributor(db, username, username).await;
    set_role(db, id, "admin").await;
}

/// When each Revision of `park` was erased, oldest Revision first.
async fn erasure_times(db: &PgPool, park: Uuid) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT erased_at::text FROM revision WHERE record_type = 'park' AND record_id = $1 ORDER BY id",
    )
    .bind(park)
    .fetch_all(db)
    .await
    .unwrap()
}

/// Only Admins Delete; anyone else, or no one, is refused, and nothing changes.
#[sqlx::test]
async fn only_admins_delete(db: PgPool) {
    cast(&db).await;
    let (park, _) = edited_park(&db).await;
    let before = revisions_of_park(&db, park).await;

    for username in [MODERATOR, TRUSTED, EDITOR, NEWCOMER] {
        let error = delete(&db, park, username).await.unwrap_err();
        assert_eq!(error, format!("{username} is not an Admin"));
    }
    for username in ["nobody", "system"] {
        let error = delete(&db, park, username).await.unwrap_err();
        assert_eq!(
            error,
            format!("no Contributor has the username {username:?}")
        );
    }

    assert_eq!(public_park(&db, park).await.0, StatusCode::OK);
    assert_eq!(revisions_of_park(&db, park).await, before);
}

/// The Admin's reason, which is public, is left on the creation once everything else is erased.
#[sqlx::test]
async fn a_reason_is_kept_on_the_creation(db: PgPool) {
    cast(&db).await;
    let (park, creation) = edited_park(&db).await;

    padb_api::admin::run(
        &db,
        &common::args(&[
            "delete",
            "park",
            &park.to_string(),
            "--as",
            ADMIN,
            "--reason",
            "  Legal takedown ",
        ]),
    )
    .await
    .unwrap();

    let revisions = revisions_of_park(&db, park).await;
    assert_eq!(revisions[0].id, creation);
    assert_eq!(
        revisions[0].rejected_reason.as_deref(),
        Some("Legal takedown")
    );
    for revision in &revisions[1..] {
        assert_eq!(revision.rejected_reason, None, "{revision:?}");
        assert_eq!(revision.changes, json!({}), "{revision:?}");
    }
}

#[sqlx::test]
async fn a_reason_too_long_or_misplaced_is_refused(db: PgPool) {
    cast(&db).await;
    let (park, _) = edited_park(&db).await;
    let id = park.to_string();
    let long = "x".repeat(501);

    let error = padb_api::admin::run(
        &db,
        &common::args(&["delete", "park", &id, "--as", ADMIN, "--reason", &long]),
    )
    .await
    .unwrap_err();
    assert!(error.contains("at most 500 characters"), "{error}");
    let error = padb_api::admin::run(
        &db,
        &common::args(&["delete", "park", &id, "--as", ADMIN, "--why", "Spam"]),
    )
    .await
    .unwrap_err();
    assert!(error.contains("[--reason <reason>]"), "{error}");

    assert_eq!(public_park(&db, park).await.0, StatusCode::OK);
}

/// A ban refuses every write, so a banned Admin's Delete too. See ADR 0013
#[sqlx::test]
async fn a_banned_admin_is_refused(db: PgPool) {
    cast(&db).await;
    let (park, _) = edited_park(&db).await;
    padb_api::admin::run(&db, &common::args(&["ban", ADMIN]))
        .await
        .unwrap();

    let error = delete(&db, park, ADMIN).await.unwrap_err();

    assert_eq!(error, format!("{ADMIN} is banned"));
    assert_eq!(public_park(&db, park).await.0, StatusCode::OK);
}

#[sqlx::test]
async fn an_unknown_park_is_refused(db: PgPool) {
    cast(&db).await;
    let unknown = Uuid::now_v7();
    assert_eq!(
        delete(&db, unknown, ADMIN).await.unwrap_err(),
        format!("no Park has the ID {unknown}")
    );
    let error = padb_api::admin::run(
        &db,
        &common::args(&["delete", "park", "not-an-id", "--as", ADMIN]),
    )
    .await
    .unwrap_err();
    assert_eq!(error, "\"not-an-id\" is not an ID");
}

/// Deleting is the CLI's alone: no route on either router answers it.
#[sqlx::test]
async fn there_is_no_http_route_for_delete(db: PgPool) {
    for spec in [padb_api::public_openapi(), padb_api::internal_openapi()] {
        let spec = serde_json::to_value(spec).unwrap();
        for (path, operations) in spec["paths"].as_object().unwrap() {
            // Only a Contributor's own account, which isn't a record, is deleted over HTTP
            assert!(
                operations.get("delete").is_none() || path == "/contributors/me",
                "{path} has a DELETE"
            );
            assert!(!path.contains("delete"), "{path}");
        }
    }
    cast(&db).await;
    let park = id_of(&live_park(&db, alton_towers()).await);
    let (status, _) = common::delete_as(
        common::internal_router(db.clone()),
        &format!("/parks/{park}"),
        Some(&common::tokens::token(ADMIN)),
    )
    .await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(public_park(&db, park).await.0, StatusCode::OK);
}

#[sqlx::test]
async fn the_binary_deletes(db: PgPool) {
    cast(&db).await;
    let (park, _) = edited_park(&db).await;
    let id = park.to_string();

    assert_eq!(
        run_admin_binary(&db, &["delete", "park", &id, "--as", MODERATOR]).await,
        (false, format!("{MODERATOR} is not an Admin"))
    );
    assert_eq!(
        run_admin_binary(
            &db,
            &["delete", "park", &id, "--as", ADMIN, "--reason", "Spam"]
        )
        .await,
        (true, format!("Park {park} is Deleted"))
    );
    assert_eq!(public_park(&db, park).await.0, StatusCode::GONE);
}
