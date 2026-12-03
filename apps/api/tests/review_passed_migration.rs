//! The migration that passes every existing Contributor through review, so their saves keep going live. See ADR 0013

use sqlx::PgPool;

const MIGRATION: &str =
    include_str!("../migrations/20261203000001_existing_contributors_pass_review.sql");

/// When `username` passed review, in seconds since 1970, or none while in review.
async fn passed_at(db: &PgPool, username: &str) -> Option<i64> {
    sqlx::query_scalar(
        "SELECT extract(epoch FROM review_passed_at)::bigint FROM contributor WHERE username = $1",
    )
    .bind(username)
    .fetch_one(db)
    .await
    .unwrap()
}

#[sqlx::test]
async fn passes_every_contributor_in_review_and_keeps_when_others_passed(db: PgPool) {
    sqlx::query(
        "INSERT INTO contributor (auth_user_id, username, review_passed_at)
         VALUES ('user-1', 'in_review', NULL), ('user-2', 'passed', '2026-01-01T00:00:00Z')",
    )
    .execute(&db)
    .await
    .unwrap();
    let system = passed_at(&db, "system").await;

    sqlx::raw_sql(MIGRATION).execute(&db).await.unwrap();

    assert!(passed_at(&db, "in_review").await.is_some());
    assert_eq!(passed_at(&db, "passed").await, Some(1_767_225_600));
    assert_eq!(passed_at(&db, "system").await, system);
}
