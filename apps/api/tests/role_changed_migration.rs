//! The migration that records who last changed an account's role and when. See ADR 0013

use sqlx::PgPool;

/// Who changed a role is kept exactly when its time is.
#[sqlx::test]
async fn a_role_change_always_says_who_made_it(db: PgPool) {
    for (changed_at, changed_by) in [
        ("now()", "NULL"),
        ("NULL", "'00000000-0000-7000-8000-000000000001'"),
    ] {
        let inserted = sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "INSERT INTO contributor (auth_user_id, username, role_changed_at, role_changed_by)
             VALUES ('user-1', 'coaster_fan', {changed_at}, {changed_by})"
        )))
        .execute(&db)
        .await;
        let error = inserted.unwrap_err();
        assert_eq!(
            error.as_database_error().unwrap().constraint(),
            Some("contributor_role_changed_together"),
            "{changed_at}, {changed_by}"
        );
    }
}
