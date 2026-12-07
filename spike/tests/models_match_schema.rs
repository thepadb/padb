// PROTOTYPE: every model's columns exist in the migrated schema, with matching nullability.
use app::models::*;
use laravel::db;
use laravel::model::Model;
use laravel::testing::prelude::*;

#[derive(Debug, db::FromRow)]
struct DbColumn {
    column_name: String,
    is_nullable: String,
    column_default: Option<String>,
}

async fn check<M: Model>() -> Vec<String> {
    let table = M::META.table;
    let columns: Vec<DbColumn> = db::query!(
        "SELECT column_name::text, is_nullable::text, column_default::text FROM information_schema.columns WHERE table_schema = current_schema() AND table_name = {table}"
    )
    .select_as()
    .await
    .unwrap();
    let mut problems = Vec::new();
    if columns.is_empty() {
        problems.push(format!("{table}: no such table"));
    }
    for field in M::META.columns {
        match columns.iter().find(|c| c.column_name == field.name) {
            None => problems.push(format!("{table}.{}: missing from the database", field.name)),
            Some(c) if field.required && c.is_nullable == "YES" => {
                problems.push(format!("{table}.{}: nullable in the database but not an Option", field.name))
            }
            _ => {}
        }
    }
    for c in &columns {
        let in_model = M::META.columns.iter().any(|f| f.name == c.column_name);
        if !in_model && c.is_nullable == "NO" && c.column_default.is_none() {
            problems.push(format!("{table}.{}: required by the database but not on the model", c.column_name));
        }
    }
    problems
}

#[laravel::test]
async fn models_match_the_schema(_app: Application) {
    let mut problems = Vec::new();
    problems.extend(check::<User>().await);
    problems.extend(check::<Contributor>().await);
    problems.extend(check::<Park>().await);
    problems.extend(check::<ParkName>().await);
    problems.extend(check::<Revision>().await);
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}
