//! The migration that ends every Park's Name History with its current name, run against Parks saved before it. See ADR 0018

use sqlx::PgPool;
use uuid::Uuid;

const MIGRATION: &str =
    include_str!("../migrations/20261201000001_park_name_history_current_name.sql");

/// Saves a Park the way the API did before ADR 0018: its name apart from its Name History.
async fn old_park(db: &PgPool, name: &str, history: &[&str]) -> Uuid {
    let (id,): (Uuid,) =
        sqlx::query_as("INSERT INTO park (name, country) VALUES ($1, 'GB') RETURNING id")
            .bind(name)
            .fetch_one(db)
            .await
            .unwrap();
    for (position, former) in history.iter().enumerate() {
        sqlx::query("INSERT INTO park_name_history (park_id, position, name) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(position as i32)
            .bind(former)
            .execute(db)
            .await
            .unwrap();
    }
    id
}

async fn names(db: &PgPool, id: Uuid) -> Vec<(String, Option<String>)> {
    sqlx::query_as(
        "SELECT name, first_used_on::text FROM park_name_history WHERE park_id = $1 ORDER BY position",
    )
    .bind(id)
    .fetch_all(db)
    .await
    .unwrap()
}

async fn count(db: &PgPool, table: &str, id: Uuid) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT count(*) FROM {table} WHERE record_id = $1"
    )))
    .bind(id)
    .fetch_one(db)
    .await
    .unwrap()
}

#[sqlx::test]
async fn appends_the_current_name_undated_where_it_is_missing(db: PgPool) {
    let without = old_park(&db, "Alton Towers", &[]).await;
    let former = old_park(&db, "Emerald Park", &["Tayto Park"]).await;
    let already = old_park(&db, "Thorpe Park", &["Thorpe Park"]).await;

    sqlx::raw_sql(MIGRATION).execute(&db).await.unwrap();

    assert_eq!(
        names(&db, without).await,
        [("Alton Towers".to_owned(), None)]
    );
    assert_eq!(
        names(&db, former).await,
        [
            ("Tayto Park".to_owned(), None),
            ("Emerald Park".to_owned(), None)
        ]
    );
    assert_eq!(
        names(&db, already).await,
        [("Thorpe Park".to_owned(), None)]
    );
}

#[sqlx::test]
async fn records_each_change_as_a_revision_and_a_change(db: PgPool) {
    let changed = old_park(&db, "Emerald Park", &["Tayto Park"]).await;
    let unchanged = old_park(&db, "Thorpe Park", &["Thorpe Park"]).await;

    sqlx::raw_sql(MIGRATION).execute(&db).await.unwrap();

    let (changes,): (serde_json::Value,) =
        sqlx::query_as("SELECT changes FROM revision WHERE record_id = $1")
            .bind(changed)
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(
        changes,
        serde_json::json!({ "name_history": { "added": [{ "position": 1, "name": "Emerald Park", "first_used": null }] } })
    );
    assert_eq!(count(&db, "change", changed).await, 1);
    assert_eq!(count(&db, "revision", unchanged).await, 0);
    assert_eq!(count(&db, "change", unchanged).await, 0);
}

#[sqlx::test]
async fn running_it_again_changes_nothing(db: PgPool) {
    let id = old_park(&db, "Emerald Park", &["Tayto Park"]).await;
    sqlx::raw_sql(MIGRATION).execute(&db).await.unwrap();
    sqlx::raw_sql(MIGRATION).execute(&db).await.unwrap();
    assert_eq!(names(&db, id).await.len(), 2);
    assert_eq!(count(&db, "revision", id).await, 1);
}
