//! OpenAPI 3.1 document and public docs page checks. See ADR 0025.

use laravel::testing::prelude::*;
use serde_json::Value;

#[laravel::test]
async fn openapi_document_lists_every_public_v1_operation_and_schemas(
    app: Application,
) -> laravel::Result<()> {
    laravel_openapi::remember_routes(&app);
    let response = app.get("/docs/api.json").await;
    response.assert_ok();
    let doc: Value = serde_json::from_str(&response.text()).unwrap();

    assert!(
        doc["openapi"]
            .as_str()
            .is_some_and(|version| version.starts_with("3.1")),
        "expected OpenAPI 3.1, got {}",
        doc["openapi"]
    );

    let scheme = &doc["components"]["securitySchemes"]["apiKey"];
    assert_eq!(scheme["type"], "http");
    assert_eq!(scheme["scheme"], "bearer");
    assert_eq!(doc["security"], serde_json::json!([{"apiKey": []}, {}]));

    let paths = doc["paths"].as_object().expect("paths object");
    for (path, item) in paths {
        assert!(item["get"]["security"].is_null(), "{path}");
        let responses = item["get"]["responses"].as_object().expect(path);
        assert_eq!(
            responses["401"]["content"]["application/json"]["schema"]["$ref"],
            "#/components/schemas/ErrorBody",
            "{path}"
        );
        let rate_limited = &responses["429"];
        assert_eq!(
            rate_limited["content"]["application/json"]["schema"]["$ref"],
            "#/components/schemas/ErrorBody",
            "{path}"
        );
        for (status, response) in responses {
            for name in ["X-RateLimit-Limit", "X-RateLimit-Remaining"] {
                assert_eq!(
                    response["headers"][name]["schema"]["type"], "integer",
                    "{path} {status}"
                );
            }
        }
        assert_eq!(
            rate_limited["headers"]["Retry-After"]["schema"]["type"], "integer",
            "{path}"
        );
    }
    let mut operations: Vec<String> = paths
        .iter()
        .flat_map(|(path, item)| {
            item.as_object()
                .unwrap()
                .keys()
                .filter(|key| {
                    matches!(
                        key.as_str(),
                        "get" | "post" | "put" | "patch" | "delete" | "head" | "options"
                    )
                })
                .map(move |method| format!("{} {path}", method.to_uppercase()))
        })
        .collect();
    operations.sort();
    assert_eq!(
        operations,
        vec![
            "GET /changes",
            "GET /contributors/{username}",
            "GET /contributors/{username}/revisions",
            "GET /countries",
            "GET /destinations",
            "GET /districts",
            "GET /districts/{district}",
            "GET /districts/{district}/revisions",
            "GET /events",
            "GET /events/{event}",
            "GET /events/{event}/revisions",
            "GET /health",
            "GET /hotels",
            "GET /hotels/{hotel}",
            "GET /hotels/{hotel}/revisions",
            "GET /manufacturers",
            "GET /manufacturers/{manufacturer}",
            "GET /manufacturers/{manufacturer}/revisions",
            "GET /meet-and-greets",
            "GET /meet-and-greets/{meet_and_greet}",
            "GET /meet-and-greets/{meet_and_greet}/revisions",
            "GET /operators",
            "GET /operators/{operator}",
            "GET /operators/{operator}/revisions",
            "GET /parks",
            "GET /parks/{park}",
            "GET /parks/{park}/revisions",
            "GET /resorts",
            "GET /resorts/{resort}",
            "GET /resorts/{resort}/revisions",
            "GET /restaurants",
            "GET /restaurants/{restaurant}",
            "GET /restaurants/{restaurant}/revisions",
            "GET /ride-models",
            "GET /ride-models/{ride_model}",
            "GET /ride-models/{ride_model}/revisions",
            "GET /rides",
            "GET /rides/{ride}",
            "GET /rides/{ride}/revisions",
            "GET /shops",
            "GET /shops/{shop}",
            "GET /shops/{shop}/revisions",
            "GET /shows",
            "GET /shows/{show}",
            "GET /shows/{show}/revisions",
            "GET /walk-throughs",
            "GET /walk-throughs/{walk_through}",
            "GET /walk-throughs/{walk_through}/revisions",
        ]
    );

    // Check `limit` parameter constraints on GET /parks
    let changes = &doc["paths"]["/changes"]["get"];
    let params = changes["parameters"]
        .as_array()
        .expect("list changes parameters");
    for name in ["after", "limit"] {
        assert!(params.iter().any(|param| param["name"] == name), "{name}");
    }
    assert_eq!(
        changes["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
        "#/components/schemas/ChangePageResource"
    );

    let params = doc["paths"]["/parks"]["get"]["parameters"]
        .as_array()
        .expect("list parks parameters");
    let limit = params
        .iter()
        .find(|param| param["name"] == "limit")
        .expect("limit parameter");
    assert_eq!(limit["schema"]["minimum"], 1);
    assert_eq!(limit["schema"]["maximum"], 100);
    assert_eq!(limit["schema"]["default"], 50);
    let district_params = doc["paths"]["/districts"]["get"]["parameters"]
        .as_array()
        .expect("list District parameters");
    for name in ["after", "limit", "resort"] {
        assert!(
            district_params
                .iter()
                .any(|param| param["name"] == name && param["in"] == "query"),
            "missing District query parameter: {name}",
        );
    }
    assert!(doc["paths"]["/districts/{district}"]["get"]["responses"]["410"].is_object());
    let ride_params = doc["paths"]["/rides"]["get"]["parameters"]
        .as_array()
        .expect("list rides parameters");
    assert!(
        ride_params
            .iter()
            .any(|param| param["name"] == "manufacturer" && param["in"] == "query")
    );
    assert!(
        ride_params
            .iter()
            .any(|param| param["name"] == "ride_model" && param["in"] == "query")
    );
    let model_params = doc["paths"]["/ride-models"]["get"]["parameters"]
        .as_array()
        .expect("list Ride Models parameters");
    assert!(
        model_params
            .iter()
            .any(|param| param["name"] == "manufacturer" && param["in"] == "query")
    );
    let show_params = doc["paths"]["/shows"]["get"]["parameters"]
        .as_array()
        .expect("list shows parameters");
    assert!(
        show_params
            .iter()
            .any(|param| param["name"] == "park" && param["in"] == "query")
    );
    for path in [
        "/meet-and-greets",
        "/walk-throughs",
        "/restaurants",
        "/shops",
        "/events",
    ] {
        let params = paths[path]["get"]["parameters"].as_array().unwrap();
        for name in ["park", "after", "limit"] {
            assert!(
                params
                    .iter()
                    .any(|param| param["name"] == name && param["in"] == "query"),
                "{path}: {name}"
            );
        }
    }
    let event_params = paths["/events"]["get"]["parameters"].as_array().unwrap();
    assert!(
        event_params
            .iter()
            .any(|param| param["name"] == "season" && param["in"] == "query")
    );
    assert_eq!(
        doc["paths"]["/parks/{park}"]["get"]["responses"]["410"]["description"],
        "The Park was removed"
    );
    let revision_schema = &paths["/parks/{park}/revisions"]["get"]["responses"]["200"]["content"]["application/json"]
        ["schema"];
    assert!(!revision_schema.is_null());
    for path in [
        "/manufacturers/{manufacturer}/revisions",
        "/operators/{operator}/revisions",
        "/ride-models/{ride_model}/revisions",
        "/rides/{ride}/revisions",
        "/shows/{show}/revisions",
        "/meet-and-greets/{meet_and_greet}/revisions",
        "/walk-throughs/{walk_through}/revisions",
        "/restaurants/{restaurant}/revisions",
        "/shops/{shop}/revisions",
        "/events/{event}/revisions",
    ] {
        assert_eq!(
            &paths[path]["get"]["responses"]["200"]["content"]["application/json"]["schema"],
            revision_schema,
            "{path}"
        );
    }

    // Check component schemas exist for every public response type
    let schemas = doc["components"]["schemas"]
        .as_object()
        .expect("component schemas");
    assert_eq!(
        paths["/resorts/{resort}"]["get"]["responses"]["200"]["content"]["application/json"]["schema"]
            ["$ref"],
        "#/components/schemas/ResortDetailResource"
    );
    assert_eq!(
        schemas["ResortDetailResource"]["properties"]["operator_history"]["items"]["$ref"],
        "#/components/schemas/OperatorHistoryEntryResource"
    );
    for expected in [
        "ContributorProfile",
        "CountryResource",
        "CountriesResource",
        "ManufacturerResource",
        "ManufacturerRefResource",
        "ManufacturerPageResource",
        "ManufacturerRemoved",
        "OperatorResource",
        "OperatorRefResource",
        "OperatorPageResource",
        "OperatorRemoved",
        "OperatorHistoryEntryResource",
        "ParkResource",
        "ParkPageResource",
        "RideResource",
        "RidePageResource",
        "RideParkResource",
        "RideRemoved",
        "RideModelResource",
        "RideModelPageResource",
        "RideModelRefResource",
        "RideModelRemoved",
        "ShowResource",
        "ShowPageResource",
        "ShowRemoved",
        "MeetAndGreetResource",
        "MeetAndGreetPageResource",
        "MeetAndGreetRemoved",
        "WalkThroughResource",
        "WalkThroughPageResource",
        "WalkThroughRemoved",
        "RestaurantResource",
        "RestaurantPageResource",
        "RestaurantRemoved",
        "ShopResource",
        "ShopPageResource",
        "ShopRemoved",
        "EventResource",
        "EventPageResource",
        "EventRemoved",
        "Season",
        "OccurrenceResource",
        "OccurrenceMemberResource",
        "MemberKind",
        "EventRefResource",
        "SeasonalOccurrenceResource",
        "Category",
        "CoasterStatsResource",
        "RevisionPage",
        "AreaResource",
        "StatusHistoryEntryResource",
        "NameHistoryEntryResource",
        "ParkStatus",
        "PartialDate",
        "ErrorBody",
    ] {
        assert!(
            schemas.contains_key(expected),
            "missing schema {expected} in {:?}",
            schemas.keys().collect::<Vec<_>>()
        );
    }

    for name in [
        "RideResource",
        "ShowResource",
        "MeetAndGreetResource",
        "WalkThroughResource",
        "RestaurantResource",
        "ShopResource",
    ] {
        for field in ["seasonal", "occurrences"] {
            assert!(
                schemas[name]["properties"].get(field).is_some(),
                "no {field} property in {name}"
            );
        }
    }
    assert!(
        schemas["OccurrenceResource"]["properties"]
            .get("members")
            .is_some()
    );

    let coaster = &schemas["CoasterStatsResource"]["properties"];
    for field in ["height_m", "drop_m", "length_m"] {
        assert!(
            coaster[field]["description"]
                .as_str()
                .unwrap()
                .contains("metres")
        );
    }
    assert!(
        coaster["top_speed_kmh"]["description"]
            .as_str()
            .unwrap()
            .contains("km/h")
    );
    for name in ["RideResource", "RideModelResource"] {
        assert!(
            schemas[name]["properties"].get("coaster").is_some(),
            "no coaster property in {name}"
        );
    }

    assert_eq!(
        schemas["RevisionState"]["enum"],
        serde_json::json!(["pending", "accepted", "rejected"])
    );

    Ok(())
}

#[laravel::test]
async fn docs_page_is_served(app: Application) -> laravel::Result<()> {
    laravel_openapi::remember_routes(&app);
    let response = app.get("/docs/api").await;
    response.assert_ok();
    let html = response.text();
    assert!(
        html.contains("<!doctype html>") && html.contains("<elements-api"),
        "expected /docs/api HTML to render API docs page, got: {}",
        &html[..html.len().min(300)]
    );
    Ok(())
}

#[tokio::test]
async fn docs_page_is_served_in_production() -> laravel::Result<()> {
    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("APP_DEBUG", "false"),
            (
                "DB_READ_ONLY_URL",
                &std::env::var("DB_READ_ONLY_URL").expect("DB_READ_ONLY_URL"),
            ),
        ])
        .create();
    laravel_openapi::remember_routes(&app);
    let response = app.get("/docs/api").await;
    response.assert_ok();
    assert!(response.text().contains("<!doctype html>"));
    Ok(())
}
