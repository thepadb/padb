use app::models::{Dump, DumpFile};
use laravel::db::Json;
use laravel::model::create;
use laravel::str::uuid7;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

#[laravel::test]
async fn data_is_public_before_any_dump_exists(app: Application) {
    let response = app.get("/data").await;
    response
        .assert_ok()
        .assert_inertia()
        .component("Data")
        .equals("dump", json!(null));
    response
        .assert_head()
        .title("Data · Parks & Attractions Database");
}

#[tokio::test]
async fn data_lists_the_latest_dump_files_and_cursor() -> laravel::Result<()> {
    let app = app::testing::configure()
        .with_envs([
            ("AWS_BUCKET", "padb-test"),
            ("AWS_URL", "https://downloads.example.com/data/"),
        ])
        .create();
    let cursor = "00000000000000420000000000000017";
    app.scope(async || {
        create!(Dump {
            id: uuid7(),
            created_at: Timestamp::from_second(1_797_417_000).unwrap(),
            cursor: Some(cursor.to_owned()),
            files: Json(vec![
                DumpFile {
                    path: "latest/parks.jsonl".to_owned(),
                    format: "jsonl".to_owned(),
                    record_type: Some("park".to_owned()),
                    size: 1234,
                },
                DumpFile {
                    path: "latest/parks.csv".to_owned(),
                    format: "csv".to_owned(),
                    record_type: Some("park".to_owned()),
                    size: 432,
                },
                DumpFile {
                    path: "latest/parks.sql".to_owned(),
                    format: "sql".to_owned(),
                    record_type: Some("park".to_owned()),
                    size: 753,
                },
                DumpFile {
                    path: "latest/LICENSE.txt".to_owned(),
                    format: "txt".to_owned(),
                    record_type: None,
                    size: 200,
                },
            ]),
        })
        .await?;
        create!(Dump {
            id: uuid7(),
            created_at: Timestamp::from_second(1_797_330_600).unwrap(),
            cursor: None::<String>,
            files: Json(Vec::<DumpFile>::new()),
        })
        .await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    app.get("/data")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Data")
        .equals(
            "dump",
            json!({
                "created_at": "2026-12-16T10:30:00Z",
                "cursor": cursor,
                "files": [
                    {"name": "parks.jsonl", "url": "https://downloads.example.com/data/latest/parks.jsonl", "size": 1234},
                    {"name": "parks.csv", "url": "https://downloads.example.com/data/latest/parks.csv", "size": 432},
                    {"name": "parks.sql", "url": "https://downloads.example.com/data/latest/parks.sql", "size": 753},
                    {"name": "LICENSE.txt", "url": "https://downloads.example.com/data/latest/LICENSE.txt", "size": 200}
                ]
            }),
        );
    Ok(())
}

#[tokio::test]
async fn data_does_not_present_a_published_dump_without_a_download_disk() -> laravel::Result<()> {
    let app = app::testing::configure()
        .with_env("AWS_BUCKET", "")
        .create();
    app.scope(async || {
        create!(Dump {
            id: uuid7(),
            created_at: laravel::now(),
            cursor: None::<String>,
            files: Json(vec![DumpFile {
                path: "latest/parks.jsonl".to_owned(),
                format: "jsonl".to_owned(),
                record_type: Some("park".to_owned()),
                size: 1234,
            }]),
        })
        .await
    })
    .await?;

    app.get("/data").await.assert_status(500);
    Ok(())
}
