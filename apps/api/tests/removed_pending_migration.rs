//! The migration that Rejects the Pending Revisions of Parks Removed before Removing Rejected them, as at their Removal
//! and by whoever Removed them, so none is left in the queue or counts against its Contributor. See ADR 0012

mod common;

use axum::http::StatusCode;
use common::review::*;
use serde_json::json;
use sqlx::PgPool;

const MIGRATION: &str =
    include_str!("../migrations/20261205000003_removed_records_reject_pending.sql");

#[sqlx::test]
async fn rejects_pending_revisions_of_removed_parks_as_at_their_removal(db: PgPool) {
    cast(&db).await;
    let removed = id_of(&live_park(&db, alton_towers()).await);
    let creation = id_of(&revisions_of(&db, EDITOR).await[0]);
    let orphaned = pending_update(&db, removed, json!({ "country": "FR" })).await;
    let kept_park = id_of(&live_park(&db, alton_towers()).await);
    let kept = pending_update(&db, kept_park, json!({ "country": "DE" })).await;
    let (status, body) = reject_as(&db, MODERATOR, creation, json!({ "reason": "Spam" })).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // As Removing left it before it Rejected Pending Revisions
    sqlx::query(
        "UPDATE revision SET rejected_by = NULL, rejected_at = NULL, rejected_with_record = false WHERE id = $1",
    )
    .bind(orphaned)
    .execute(&db)
    .await
    .unwrap();
    let removed_at = rejection_of(&db, creation).await.rejected_at;

    sqlx::raw_sql(MIGRATION).execute(&db).await.unwrap();

    let orphaned = rejection_of(&db, orphaned).await;
    assert_eq!(orphaned.state, "rejected");
    assert_eq!(orphaned.rejected_by.as_deref(), Some(MODERATOR));
    assert_eq!(orphaned.rejected_at, removed_at);
    assert!(orphaned.rejected_with_record);
    let kept = rejection_of(&db, kept).await;
    assert_eq!(kept.state, "pending");
    assert_eq!(kept.rejected_by, None);
    assert!(!kept.rejected_with_record);
    let (_, queue) = queue_as(&db, MODERATOR).await;
    assert_eq!(
        queue["revisions"][0]["contributor"]["rejected"], 0,
        "{queue}"
    );
}
