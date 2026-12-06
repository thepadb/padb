//! The migration that records who banned an account, run against bans made before it. See ADR 0013

use sqlx::PgPool;

const MIGRATION: &str = include_str!("../migrations/20261206000001_contributor_banned_by.sql");

#[sqlx::test]
async fn bans_made_before_it_are_by_the_system_contributor(db: PgPool) {
    // As the table was before it
    sqlx::raw_sql("ALTER TABLE contributor DROP COLUMN banned_by")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO contributor (auth_user_id, username, banned_at)
         VALUES ('user-1', 'vandal', '2026-01-01'), ('user-2', 'editor', NULL)",
    )
    .execute(&db)
    .await
    .unwrap();

    sqlx::raw_sql(MIGRATION).execute(&db).await.unwrap();

    let bans: Vec<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT c.username, c.banned_at::date::text, b.username
         FROM contributor c LEFT JOIN contributor b ON b.id = c.banned_by
         ORDER BY c.username",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(
        bans,
        vec![
            ("editor".to_owned(), None, None),
            ("system".to_owned(), None, None),
            (
                "vandal".to_owned(),
                Some("2026-01-01".to_owned()),
                Some("system".to_owned())
            ),
        ]
    );
}

/// Who banned an account is kept exactly while it's banned.
#[sqlx::test]
async fn a_ban_always_says_who_made_it(db: PgPool) {
    for (banned_at, banned_by) in [
        ("now()", "NULL"),
        ("NULL", "'00000000-0000-7000-8000-000000000001'"),
    ] {
        let inserted = sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO contributor (auth_user_id, username, banned_at, banned_by)
             VALUES ('user-1', 'vandal', {banned_at}, {banned_by})"
        )))
        .execute(&db)
        .await;
        let error = inserted.unwrap_err();
        assert_eq!(
            error.as_database_error().unwrap().constraint(),
            Some("contributor_banned_together"),
            "{banned_at}, {banned_by}"
        );
    }
}
