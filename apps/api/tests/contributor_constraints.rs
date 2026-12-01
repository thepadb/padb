//! The database keeps a Contributor's accepted terms whole, and usernames unique ignoring case, even when the API is bypassed.

use sqlx::PgPool;

async fn insert(
    db: &PgPool,
    username: &str,
    accepted_at: &str,
    version: &str,
) -> Result<(), sqlx::Error> {
    let sql = format!(
        "INSERT INTO contributor (auth_user_id, username, terms_accepted_at, terms_version)
         VALUES ($1, $1, {accepted_at}, {version})"
    );
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(username)
        .execute(db)
        .await
        .map(|_| ())
}

fn is_check_violation(result: &Result<(), sqlx::Error>) -> bool {
    matches!(result, Err(sqlx::Error::Database(error)) if error.is_check_violation())
}

#[sqlx::test]
async fn terms_accepted_at_and_terms_version_are_set_together(db: PgPool) {
    let half_set = insert(&db, "alice", "now()", "NULL").await;
    assert!(is_check_violation(&half_set), "{half_set:?}");
    let half_set = insert(&db, "bob", "NULL", "'2026-12-01'").await;
    assert!(is_check_violation(&half_set), "{half_set:?}");

    insert(&db, "carol", "now()", "'2026-12-01'").await.unwrap();
    insert(&db, "dave", "NULL", "NULL").await.unwrap();
}

#[sqlx::test]
async fn usernames_are_unique_ignoring_case(db: PgPool) {
    insert(&db, "alice", "NULL", "NULL").await.unwrap();
    let clash = insert(&db, "ALICE", "NULL", "NULL").await;
    assert!(
        matches!(&clash, Err(sqlx::Error::Database(error)) if error.is_unique_violation()),
        "{clash:?}"
    );
}
