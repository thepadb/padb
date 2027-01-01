//! Public API tests for reading a single Park, its Areas, Status History and Name History.

use app::models::{Area, Park, ParkNameHistory, ParkStatus, ParkStatusHistory, PartialDate};
use laravel::model::create;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

#[laravel::test]
async fn reads_a_park_by_id_with_empty_histories_and_areas(
    app: Application,
) -> laravel::Result<()> {
    let park = create!(Park {
        name: "Alton Towers".to_owned(),
        country: "GB-ENG".to_owned(),
    })
    .await?;
    create!(ParkNameHistory {
        park_id: park.id,
        position: 0,
        name: "Alton Towers".to_owned(),
    })
    .await?;

    let response = app.get(format!("/api/v1/parks/{}", park.id)).await;
    response.assert_ok();
    let body: Value = serde_json::from_str(&response.text()).unwrap();
    assert_eq!(
        body,
        json!({
            "id": park.id.to_string(),
            "name": "Alton Towers",
            "country": "GB-ENG",
            "resort": null,
            "status_history": [],
            "name_history": [{ "name": "Alton Towers", "first_used": null }],
            "areas": [],
            "operator_history": []
        })
    );
    Ok(())
}

#[laravel::test]
async fn unknown_id_returns_404(app: Application) -> laravel::Result<()> {
    let unknown = Uuid::new_v4();
    let response = app.get(format!("/api/v1/parks/{unknown}")).await;
    response.assert_not_found();
    assert_eq!(
        serde_json::from_str::<Value>(&response.text()).unwrap(),
        json!({ "error": "Park not found" })
    );
    Ok(())
}

#[laravel::test]
async fn malformed_park_id_is_a_client_error(app: Application) -> laravel::Result<()> {
    let malformed = app.get("/api/v1/parks/not-a-uuid").await;
    malformed.assert_status(400);
    assert_eq!(
        serde_json::from_str::<Value>(&malformed.text()).unwrap(),
        json!({ "error": "\"not-a-uuid\" is not a Park ID" })
    );
    Ok(())
}

#[laravel::test]
async fn reads_status_history_in_saved_order_with_partial_dates(
    app: Application,
) -> laravel::Result<()> {
    let park = create!(Park {
        name: "Camelot".to_owned(),
        country: "GB-ENG".to_owned(),
    })
    .await?;

    let entries = [
        (ParkStatus::Operating, Some("1983-05")),
        (ParkStatus::Closed, Some("2012-09-02")),
        (ParkStatus::Sbno, Some("2012")),
        (ParkStatus::Demolished, None),
    ];
    for (position, (status, began)) in entries.into_iter().enumerate() {
        let (began_date, began_precision) = began
            .map(|raw| PartialDate::parse(raw).unwrap().to_stored())
            .unzip();
        create!(ParkStatusHistory {
            park_id: park.id,
            position: position as i32,
            status,
            began_date,
            began_precision,
        })
        .await?;
    }

    let response = app.get(format!("/api/v1/parks/{}", park.id)).await;
    response.assert_ok();
    let body: Value = serde_json::from_str(&response.text()).unwrap();
    assert_eq!(
        body["status_history"],
        json!([
            { "status": "operating", "began": "1983-05" },
            { "status": "closed", "began": "2012-09-02" },
            { "status": "sbno", "began": "2012" },
            { "status": "demolished", "began": null }
        ])
    );
    Ok(())
}

#[laravel::test]
async fn reads_name_history_in_saved_order_with_partial_dates(
    app: Application,
) -> laravel::Result<()> {
    let park = create!(Park {
        name: "Alton Towers Resort".to_owned(),
        country: "GB-ENG".to_owned(),
    })
    .await?;

    let entries = [
        ("Alton Park", Some("1924")),
        ("Alton Towers", Some("1980-04")),
        ("Alton Towers Resort", Some("2008-03-15")),
    ];
    for (position, (name, first_used)) in entries.into_iter().enumerate() {
        let (first_used_date, first_used_precision) = first_used
            .map(|raw| PartialDate::parse(raw).unwrap().to_stored())
            .unzip();
        create!(ParkNameHistory {
            park_id: park.id,
            position: position as i32,
            name: name.to_owned(),
            first_used_date,
            first_used_precision,
        })
        .await?;
    }

    let response = app.get(format!("/api/v1/parks/{}", park.id)).await;
    response.assert_ok();
    let body: Value = serde_json::from_str(&response.text()).unwrap();
    assert_eq!(
        body["name_history"],
        json!([
            { "name": "Alton Park", "first_used": "1924" },
            { "name": "Alton Towers", "first_used": "1980-04" },
            { "name": "Alton Towers Resort", "first_used": "2008-03-15" }
        ])
    );
    Ok(())
}

#[laravel::test]
async fn reads_areas_in_alphabetical_order(app: Application) -> laravel::Result<()> {
    let park = create!(Park {
        name: "Alton Towers".to_owned(),
        country: "GB-ENG".to_owned(),
    })
    .await?;

    let second = create!(Area {
        park_id: park.id,
        name: "Forbidden Valley".to_owned(),
    })
    .await?;
    let first = create!(Area {
        park_id: park.id,
        name: "Dark Forest".to_owned(),
    })
    .await?;

    let response = app.get(format!("/api/v1/parks/{}", park.id)).await;
    response.assert_ok();
    let body: Value = serde_json::from_str(&response.text()).unwrap();
    assert_eq!(
        body["areas"],
        json!([
            { "id": first.id.to_string(), "name": "Dark Forest" },
            { "id": second.id.to_string(), "name": "Forbidden Valley" }
        ])
    );

    let list_response = app.get("/api/v1/parks").await;
    list_response.assert_ok();
    let list_body: Value = serde_json::from_str(&list_response.text()).unwrap();
    assert_eq!(list_body["parks"][0]["areas"], body["areas"]);
    Ok(())
}
