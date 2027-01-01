//! Public API tests for listing Parks with cursor pagination and Country filtering.

use app::models::Park;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn add_park(name: &str, country: &str) -> laravel::Result<Park> {
    create!(Park {
        name: name.to_owned(),
        country: country.to_owned(),
    })
    .await
}

#[laravel::test]
async fn lists_empty_page_when_no_parks_exist(app: Application) -> laravel::Result<()> {
    let response = app.get("/api/v1/parks").await;
    response.assert_ok();
    assert_eq!(
        serde_json::from_str::<Value>(&response.text()).unwrap(),
        json!({ "parks": [], "next": null })
    );
    Ok(())
}

#[laravel::test]
async fn pages_oldest_first_with_cursor_and_limit(app: Application) -> laravel::Result<()> {
    let mut created = Vec::new();
    for name in ["Alpha Park", "Beta Park", "Gamma Park"] {
        created.push(add_park(name, "GB-ENG").await?);
    }
    created.sort_by_key(|park| park.id);

    let first = app.get("/api/v1/parks?limit=2").await;
    first.assert_ok();
    let first_body: Value = serde_json::from_str(&first.text()).unwrap();
    let first_ids: Vec<&str> = first_body["parks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|park| park["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        first_ids,
        vec![created[0].id.to_string(), created[1].id.to_string()]
    );
    let cursor = first_body["next"].as_str().expect("next cursor");
    assert_eq!(cursor, created[1].id.to_string());

    let second = app
        .get(format!("/api/v1/parks?limit=2&after={cursor}"))
        .await;
    second.assert_ok();
    let second_body: Value = serde_json::from_str(&second.text()).unwrap();
    let second_ids: Vec<&str> = second_body["parks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|park| park["id"].as_str().unwrap())
        .collect();
    assert_eq!(second_ids, vec![created[2].id.to_string()]);
    assert!(second_body["next"].is_null());
    Ok(())
}

#[laravel::test]
async fn filters_by_country_and_combines_with_paging(app: Application) -> laravel::Result<()> {
    let gb_one = add_park("Alton Towers", "GB-ENG").await?;
    let _de = add_park("Europa-Park", "DE").await?;
    let gb_two = add_park("Thorpe Park", "GB-ENG").await?;
    let mut gb = [gb_one, gb_two];
    gb.sort_by_key(|park| park.id);

    let first = app.get("/api/v1/parks?country=GB-ENG&limit=1").await;
    first.assert_ok();
    let first_body: Value = serde_json::from_str(&first.text()).unwrap();
    assert_eq!(first_body["parks"].as_array().unwrap().len(), 1);
    assert_eq!(first_body["parks"][0]["id"], gb[0].id.to_string());
    let cursor = first_body["next"].as_str().unwrap();

    let second = app
        .get(format!(
            "/api/v1/parks?country=GB-ENG&limit=1&after={cursor}"
        ))
        .await;
    second.assert_ok();
    let second_body: Value = serde_json::from_str(&second.text()).unwrap();
    assert_eq!(second_body["parks"].as_array().unwrap().len(), 1);
    assert_eq!(second_body["parks"][0]["id"], gb[1].id.to_string());
    assert!(second_body["next"].is_null());
    Ok(())
}

#[laravel::test]
async fn refuses_bad_after_limit_and_country(app: Application) -> laravel::Result<()> {
    let bad_after = app.get("/api/v1/parks?after=not-a-uuid").await;
    bad_after.assert_status(400);

    for bad_limit in ["0", "101", "-1", "abc"] {
        let response = app.get(format!("/api/v1/parks?limit={bad_limit}")).await;
        response.assert_status(400);
    }

    for bad_country in ["XX", "gb", "GBR"] {
        let response = app
            .get(format!("/api/v1/parks?country={bad_country}"))
            .await;
        response.assert_status(400);
    }

    for repeated in [
        "/api/v1/parks?country=GB-ENG&country=FR",
        "/api/v1/parks?limit=10&limit=20",
        "/api/v1/parks?after=",
        "/api/v1/parks?limit=",
        "/api/v1/parks?country=",
    ] {
        let response = app.get(repeated).await;
        response.assert_status(400);
    }
    Ok(())
}

#[laravel::test]
async fn default_page_size_is_50_and_full_last_page_has_no_next_cursor(
    app: Application,
) -> laravel::Result<()> {
    for index in 0..50 {
        add_park(&format!("Park {index}"), "GB-ENG").await?;
    }

    let response = app.get("/api/v1/parks").await;
    response.assert_ok();
    let body: Value = serde_json::from_str(&response.text()).unwrap();
    assert_eq!(body["parks"].as_array().unwrap().len(), 50);
    assert!(body["next"].is_null());

    // Country with no Parks returns an empty list
    let empty = app.get("/api/v1/parks?country=AQ").await;
    empty.assert_ok();
    assert_eq!(
        serde_json::from_str::<Value>(&empty.text()).unwrap(),
        json!({ "parks": [], "next": null })
    );

    // Largest limit (100) is accepted
    let max_limit = app.get("/api/v1/parks?limit=100").await;
    max_limit.assert_ok();
    Ok(())
}

#[laravel::test]
async fn a_park_created_while_paging_is_visited_once(app: Application) -> laravel::Result<()> {
    let first_park = add_park("First", "GB-ENG").await?;
    let second_park = add_park("Second", "GB-ENG").await?;

    let page_one = app.get("/api/v1/parks?limit=1").await;
    page_one.assert_ok();
    let page_one_body: Value = serde_json::from_str(&page_one.text()).unwrap();
    let cursor = page_one_body["next"].as_str().unwrap();

    // Create a third Park after taking page one; UUIDv7 orders it after the first two
    let third_park = add_park("Third", "GB-ENG").await?;

    let page_two = app
        .get(format!("/api/v1/parks?limit=10&after={cursor}"))
        .await;
    page_two.assert_ok();
    let page_two_body: Value = serde_json::from_str(&page_two.text()).unwrap();

    let mut seen: Vec<String> = page_one_body["parks"]
        .as_array()
        .unwrap()
        .iter()
        .chain(page_two_body["parks"].as_array().unwrap().iter())
        .map(|park| park["id"].as_str().unwrap().to_owned())
        .collect();
    let expected = {
        let mut ids = vec![
            first_park.id.to_string(),
            second_park.id.to_string(),
            third_park.id.to_string(),
        ];
        ids.sort();
        ids
    };
    seen.sort();
    assert_eq!(seen, expected);
    Ok(())
}
