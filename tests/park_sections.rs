use app::models::{ParkNameHistory, ParkStatusHistory, Revision, User};
use laravel::db;
use laravel::hash::Password;
use laravel::model::create;
use laravel::str::{self, Uuid};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn contributor() -> laravel::Result<User> {
    create!(User {
        public_id: str::uuid7(),
        name: "",
        email: "sections@example.com",
        username: "Editor",
        email_verified_at: laravel::now(),
        password: Password::from("a long test password"),
        terms_accepted_at: laravel::now(),
        review_passed_at: laravel::now(),
        terms_version: "2026-12-01",
    })
    .await
}

async fn park(app: &Application, author: &User) -> String {
    create_park(
        app,
        author,
        json!({"country": "GB-ENG", "name": "Lakeside"}),
    )
    .await
}

async fn create_park(app: &Application, author: &User, payload: Value) -> String {
    let response = app.post("/parks").acting_as(author).json(payload).await;
    response.assert_redirect();
    response.header("location").unwrap()[7..43].to_owned()
}

async fn read_park(app: &Application, id: &str) -> Value {
    let response = app.get(format!("/api/v1/parks/{id}")).await;
    response.assert_ok();
    serde_json::from_str(&response.text()).unwrap()
}

async fn latest_changes(id: &str) -> laravel::Result<Value> {
    let revision = Revision::query()
        .filter(Revision::record_id.eq(Uuid::parse_str(id).unwrap()))
        .order_by(Revision::id.desc())
        .first()
        .await?
        .unwrap();
    Ok(serde_json::to_value(revision.changes.0).unwrap())
}

#[laravel::test]
async fn areas_are_saved_with_stable_ids_and_revision_diffs(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor().await?;
    let id = park(&app, &author).await;
    let path = format!("/parks/{id}");
    app.post(format!("{path}/areas"))
        .acting_as(&author)
        .json(json!({"version": "0", "areas": [{"name": "Woodland"}, {"name": "Pier"}]}))
        .await
        .assert_redirect_to(&path);
    let read = read_park(&app, &id).await;
    let pier = &read["areas"][0];
    let woodland = &read["areas"][1];
    assert_eq!(pier["name"], "Pier");
    assert_eq!(woodland["name"], "Woodland");
    for area in [pier, woodland] {
        assert_eq!(&area["id"].as_str().unwrap()[14..15], "7");
    }
    assert_eq!(
        latest_changes(&id).await?["areas"]["added"],
        json!([woodland, pier])
    );
    app.post(format!("{path}/areas"))
        .acting_as(&author)
        .json(json!({"version": "1", "areas": [{"id": pier["id"], "name": "Promenade"}, {"name": "Meadow"}]}))
        .await
        .assert_redirect_to(&path);
    let read = read_park(&app, &id).await;
    assert_eq!(
        read["areas"][1],
        json!({"id": pier["id"], "name": "Promenade"})
    );
    assert_eq!(
        latest_changes(&id).await?["areas"],
        json!({
            "added": [read["areas"][0]],
            "removed": [woodland],
            "changed": [{"id": pier["id"], "name": {"from": "Pier", "to": "Promenade"}}]
        })
    );
    Ok(())
}

#[laravel::test]
async fn creation_records_areas_and_histories_as_added(app: Application) -> laravel::Result<()> {
    let author = contributor().await?;
    let id = create_park(&app, &author, json!({
        "country": "GB-ENG",
        "name_history": [{"name": "Lakeside Gardens", "first_used": "1971"}, {"name": "Lakeside"}],
        "status_history": [{"status": "operating", "began": "2024-02-29"}, {"status": "closed"}],
        "areas": [{"name": "Pier"}],
    })).await;
    let park = read_park(&app, &id).await;
    assert_eq!(park["name"], "Lakeside");
    assert_eq!(
        park["name_history"],
        json!([
            {"name": "Lakeside Gardens", "first_used": "1971"},
            {"name": "Lakeside", "first_used": null}
        ])
    );
    assert_eq!(
        park["status_history"],
        json!([
            {"status": "operating", "began": "2024-02-29"},
            {"status": "closed", "began": null}
        ])
    );
    assert_eq!(&park["areas"][0]["id"].as_str().unwrap()[14..15], "7");
    app.get(format!("/parks/{id}"))
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("park.name_history", &park["name_history"])
        .equals("park.status_history", &park["status_history"])
        .equals("park.areas", &park["areas"]);
    assert_eq!(
        latest_changes(&id).await?,
        json!({
            "name": {"from": null, "to": "Lakeside"},
            "country": {"from": null, "to": "GB-ENG"},
            "name_history": {"added": [
                {"position": 0, "name": "Lakeside Gardens", "first_used": "1971"},
                {"position": 1, "name": "Lakeside", "first_used": null}
            ]},
            "status_history": {"added": [
                {"position": 0, "status": "operating", "began": "2024-02-29"},
                {"position": 1, "status": "closed", "began": null}
            ]},
            "areas": {"added": [{"id": park["areas"][0]["id"], "name": "Pier"}]}
        })
    );

    let empty = create_park(
        &app,
        &author,
        json!({
            "country": "GB-ENG", "name_history": [{"name": "Bare Fields"}], "status_history": []
        }),
    )
    .await;
    let park = read_park(&app, &empty).await;
    assert_eq!(park["status_history"], json!([]));
    assert_eq!(park["areas"], json!([]));
    let changes = latest_changes(&empty).await?;
    assert!(changes.get("status_history").is_none());
    assert!(changes.get("areas").is_none());
    let omitted = crate::park(&app, &author).await;
    assert!(
        latest_changes(&omitted)
            .await?
            .get("status_history")
            .is_none()
    );
    Ok(())
}

#[laravel::test]
async fn missing_empty_and_mixed_creation_inputs_are_refused(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor().await?;
    for data in [
        json!({"country": "GB-ENG"}),
        json!({"country": "GB-ENG", "name_history": []}),
        json!({"country": "GB-ENG", "name_history": null}),
        json!({"country": "GB-ENG", "name_history": [{"name": " "}]}),
        json!({"country": "GB-ENG", "name": "Mixed", "name_history": [{"name": "One"}]}),
        json!({"country": "GB-ENG", "name_history": [{"name": "Park"}], "status_history": null}),
        json!({"country": "GB-ENG", "name_history": [{"name": "Park"}], "areas": null}),
        json!({"country": "GB-ENG", "name_history": [{"name": "Park"}], "areas": [{"name": " "}]}),
        json!({"country": "GB-ENG", "name_history": [{"name": "Park"}], "areas": [{"id": str::uuid7(), "name": "Pier"}]}),
    ] {
        app.post("/parks")
            .acting_as(&author)
            .json(data)
            .await
            .assert_unprocessable();
    }
    app.assert_database_empty("parks").await;
    app.assert_database_empty("revisions").await;
    Ok(())
}

#[laravel::test]
async fn areas_can_be_emptied_but_omitted_and_unchanged_areas_are_kept(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor().await?;
    let id = create_park(
        &app,
        &author,
        json!({
            "country": "GB-ENG", "name": "Lakeside", "areas": [{"name": "Pier"}, {"name": "Meadow"}]
        }),
    )
    .await;
    let path = format!("/parks/{id}");
    let areas = read_park(&app, &id).await["areas"].clone();
    app.post(format!("{path}/areas"))
        .acting_as(&author)
        .json(json!({"version": "0", "areas": [areas[1], areas[0]]}))
        .await
        .assert_unprocessable()
        .assert_json_path("errors.save.0", "This save changes nothing.");
    app.post(format!("{path}/country"))
        .acting_as(&author)
        .json(json!({"version": "0", "country": "FR"}))
        .await
        .assert_redirect_to(&path);
    assert_eq!(read_park(&app, &id).await["areas"], areas);
    assert!(latest_changes(&id).await?.get("areas").is_none());
    app.post(format!("{path}/areas"))
        .acting_as(&author)
        .json(json!({"version": "1", "areas": []}))
        .await
        .assert_redirect_to(&path);
    assert_eq!(read_park(&app, &id).await["areas"], json!([]));
    assert_eq!(
        latest_changes(&id).await?["areas"],
        json!({"removed": areas})
    );
    Ok(())
}

#[laravel::test]
async fn malformed_or_unowned_areas_are_refused_beside_the_fields(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor().await?;
    let id = create_park(
        &app,
        &author,
        json!({
            "country": "GB-ENG", "name": "Lakeside", "areas": [{"name": "Pier"}]
        }),
    )
    .await;
    let foreign = create_park(
        &app,
        &author,
        json!({
            "country": "GB-ENG", "name": "Riverside", "areas": [{"name": "Bank"}]
        }),
    )
    .await;
    let original = read_park(&app, &id).await;
    let other = read_park(&app, &foreign).await;
    let pier = &original["areas"][0]["id"];
    let bank = &other["areas"][0]["id"];
    let unknown = str::uuid7();
    let path = format!("/parks/{id}/areas");
    for (areas, key, message) in [
        (
            json!([{"name": "Meadow"}, {"id": pier, "name": " \t"}]),
            "areas[1].name",
            "Enter the Area’s name.".to_owned(),
        ),
        (
            json!([{"id": bank, "name": "Bank"}]),
            "areas[0].id",
            format!(
                "Area {} is not one of this Park's Areas",
                bank.as_str().unwrap()
            ),
        ),
        (
            json!([{"id": unknown, "name": "Unknown"}]),
            "areas[0].id",
            format!("Area {unknown} is not one of this Park's Areas"),
        ),
        (
            json!([{"id": pier, "name": "Pier"}, {"id": pier, "name": "Promenade"}]),
            "areas[1].id",
            format!("Area {} was sent twice", pier.as_str().unwrap()),
        ),
    ] {
        let response = app
            .post(&path)
            .acting_as(&author)
            .json(json!({"version": "0", "areas": areas}))
            .await;
        response.assert_unprocessable();
        let body: Value = serde_json::from_str(&response.text()).unwrap();
        assert_eq!(body["errors"]["areas"][0], message);
        assert_eq!(body["errors"][key][0], message);
    }
    assert_eq!(read_park(&app, &id).await, original);
    assert_eq!(read_park(&app, &foreign).await, other);
    app.assert_database_count("revisions", 2).await;
    Ok(())
}

#[laravel::test]
async fn editing_whole_name_history_sets_the_last_name_and_records_diffs(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor().await?;
    let id = create_park(
        &app,
        &author,
        json!({
            "country": "GB-ENG", "name_history": [
                {"name": "Lakeside", "first_used": "1971"},
                {"name": "Lakeside Resort", "first_used": "1994"}
            ]
        }),
    )
    .await;
    let path = format!("/parks/{id}");
    let edit = format!("{path}/name-history");
    let initial = read_park(&app, &id).await;
    let lakeside = &initial["name_history"][0];
    let resort = &initial["name_history"][1];
    let gardens = json!({"name": "Lakeside Gardens", "first_used": "1980"});
    app.post(&edit)
        .acting_as(&author)
        .json(json!({
            "version": "0", "name_history": [lakeside, gardens, resort]
        }))
        .await
        .assert_redirect_to(&path);
    assert_eq!(
        latest_changes(&id).await?,
        json!({"name_history": {"added": [
            {"position": 1, "name": "Lakeside Gardens", "first_used": "1980"}
        ]}})
    );
    assert_eq!(
        read_park(&app, &id).await["name_history"],
        json!([lakeside, gardens, resort])
    );
    let rows = ParkNameHistory::query()
        .filter(ParkNameHistory::park_id.eq(Uuid::parse_str(&id).unwrap()))
        .order_by(ParkNameHistory::position)
        .get()
        .await?;
    assert_eq!(
        rows.iter().map(|row| row.position).collect::<Vec<_>>(),
        [0, 1, 2]
    );

    let corrected = json!({"name": "Lakeside Gardens", "first_used": "1980-04-04"});
    app.post(&edit)
        .acting_as(&author)
        .json(json!({
            "version": "1", "name_history": [lakeside, corrected]
        }))
        .await
        .assert_redirect_to(&path);
    assert_eq!(
        latest_changes(&id).await?,
        json!({
            "name": {"from": "Lakeside Resort", "to": "Lakeside Gardens"},
            "name_history": {
                "removed": [{"position": 2, "name": "Lakeside Resort", "first_used": "1994"}],
                "changed": [{"position": 1, "from": gardens, "to": corrected}]
            }
        })
    );
    app.post(&edit)
        .acting_as(&author)
        .json(json!({
            "version": "2", "name_history": [corrected, lakeside]
        }))
        .await
        .assert_redirect_to(&path);
    let park = read_park(&app, &id).await;
    assert_eq!(park["name"], "Lakeside");
    assert_eq!(park["name_history"], json!([corrected, lakeside]));
    app.post(format!("{path}/country"))
        .acting_as(&author)
        .json(json!({
            "version": "3", "country": "FR"
        }))
        .await
        .assert_redirect_to(&path);
    assert_eq!(
        read_park(&app, &id).await["name_history"],
        park["name_history"]
    );
    app.post(&edit)
        .acting_as(&author)
        .json(json!({
            "version": "4", "name_history": park["name_history"]
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("errors.save.0", "This save changes nothing.");
    app.assert_database_count("revisions", 5).await;
    Ok(())
}

#[laravel::test]
async fn invalid_name_history_is_refused_beside_the_name(app: Application) -> laravel::Result<()> {
    let author = contributor().await?;
    let id = park(&app, &author).await;
    let original = read_park(&app, &id).await;
    let edit = format!("/parks/{id}/name-history");
    for value in [
        json!(null),
        json!([]),
        json!([{"first_used": "1924"}]),
        json!([{"name": "Lakeside", "used": "1924"}]),
        json!([{"name": "Lakeside", "first_used": "1924-4"}]),
    ] {
        let response = app
            .post(&edit)
            .acting_as(&author)
            .json(json!({
                "version": "0", "name_history": value
            }))
            .await;
        response.assert_unprocessable();
        let body: Value = serde_json::from_str(&response.text()).unwrap();
        assert!(body["errors"]["name"][0].is_string(), "{body}");
        if value == json!([]) {
            assert_eq!(
                body["errors"]["name"][0],
                "A Park needs at least one name, the last being its current name"
            );
        }
    }
    for name in ["", " ", "\t", "\u{2003}"] {
        let response = app
            .post(&edit)
            .acting_as(&author)
            .json(json!({
                "version": "0", "name_history": [{"name": "Lakeside"}, {"name": name}]
            }))
            .await;
        response.assert_unprocessable();
        let body: Value = serde_json::from_str(&response.text()).unwrap();
        assert_eq!(body["errors"]["name"][0], "Enter the Park’s name.");
        assert_eq!(
            body["errors"]["name_history[1].name"][0],
            "Enter the Park’s name."
        );
    }
    app.post(&edit)
        .acting_as(&author)
        .json(json!({
            "version": "0", "name": "Wrong"
        }))
        .await
        .assert_unprocessable();
    assert_eq!(read_park(&app, &id).await, original);
    app.assert_database_count("revisions", 1).await;
    Ok(())
}

#[laravel::test]
async fn failed_area_or_history_writes_roll_back_the_record_revision_and_change_feed(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor().await?;
    let id = create_park(
        &app,
        &author,
        json!({
            "country": "GB-ENG", "name_history": [{"name": "Lakeside"}],
            "status_history": [{"status": "operating"}], "areas": [{"name": "Pier"}]
        }),
    )
    .await;
    let original = read_park(&app, &id).await;
    for (add, drop, route, payload) in [
        (
            "ALTER TABLE areas ADD CONSTRAINT refuse_save CHECK (false) NOT VALID",
            "ALTER TABLE areas DROP CONSTRAINT refuse_save",
            "areas",
            json!({"version": "0", "areas": [{"name": "Meadow"}]}),
        ),
        (
            "ALTER TABLE park_name_histories ADD CONSTRAINT refuse_save CHECK (false) NOT VALID",
            "ALTER TABLE park_name_histories DROP CONSTRAINT refuse_save",
            "name-history",
            json!({"version": "0", "name_history": [{"name": "New name"}]}),
        ),
        (
            "ALTER TABLE park_status_histories ADD CONSTRAINT refuse_save CHECK (false) NOT VALID",
            "ALTER TABLE park_status_histories DROP CONSTRAINT refuse_save",
            "status-history",
            json!({"version": "0", "status_history": [{"status": "closed"}]}),
        ),
    ] {
        let db = db::default_connection()?;
        db.query(add).statement().await?;
        app.post(format!("/parks/{id}/{route}"))
            .acting_as(&author)
            .json(payload)
            .await
            .assert_status(500);
        assert_eq!(read_park(&app, &id).await, original);
        app.assert_database_count("revisions", 1).await;
        app.assert_database_count("changes", 1).await;
        db.query(drop).statement().await?;
    }
    app.post(format!("/parks/{id}/areas"))
        .acting_as(&author)
        .json(json!({
            "version": "0", "areas": []
        }))
        .await
        .assert_redirect_to(format!("/parks/{id}"));
    Ok(())
}

#[laravel::test]
async fn status_editor_appends_or_corrects_the_last_entry(app: Application) -> laravel::Result<()> {
    let author = contributor().await?;
    let id = park(&app, &author).await;
    let path = format!("/parks/{id}");
    let edit = format!("{path}/status");
    app.post(&edit)
        .acting_as(&author)
        .form([
            ("version", "0"),
            ("operation", "add"),
            ("status", "operating"),
            ("began", "1980"),
        ])
        .await
        .assert_redirect_to(&path);
    app.post(&edit)
        .acting_as(&author)
        .json(json!({
            "version": "1", "operation": "add", "status": "closed"
        }))
        .await
        .assert_redirect_to(&path);
    app.post(&edit)
        .acting_as(&author)
        .json(json!({
            "version": "2", "operation": "fix", "status": "sbno", "began": "2000-02-29"
        }))
        .await
        .assert_redirect_to(&path);
    assert_eq!(
        read_park(&app, &id).await["status_history"],
        json!([
            {"status": "operating", "began": "1980"},
            {"status": "sbno", "began": "2000-02-29"}
        ])
    );
    assert_eq!(
        latest_changes(&id).await?,
        json!({
            "status_history": {"changed": [{
                "position": 1,
                "from": {"status": "closed", "began": null},
                "to": {"status": "sbno", "began": "2000-02-29"}
            }]}
        })
    );
    app.post(&edit)
        .acting_as(&author)
        .json(json!({
            "version": "2", "operation": "fix", "status": "closed"
        }))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "errors.save.0",
            "This Park changed while you were editing. Reload the page and try again.",
        );
    app.assert_database_count("revisions", 4).await;
    Ok(())
}

#[laravel::test]
async fn editing_whole_status_history_preserves_order_and_records_diffs(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor().await?;
    let announced = json!({"status": "announced", "began": "1979"});
    let operating = json!({"status": "operating", "began": "1980"});
    let closed = json!({"status": "closed", "began": "2007"});
    let id = create_park(
        &app,
        &author,
        json!({
            "country": "GB-ENG", "name": "Lakeside", "status_history": [announced, closed]
        }),
    )
    .await;
    let path = format!("/parks/{id}");
    let edit = format!("{path}/status-history");
    app.post(&edit)
        .acting_as(&author)
        .json(json!({
            "version": "0", "status_history": [announced, operating, closed]
        }))
        .await
        .assert_redirect_to(&path);
    assert_eq!(
        read_park(&app, &id).await["status_history"],
        json!([announced, operating, closed])
    );
    assert_status_positions(&id, &[0, 1, 2]).await?;
    assert_eq!(
        latest_changes(&id).await?,
        json!({"status_history": {
            "added": [{"position": 1, "status": "operating", "began": "1980"}]
        }})
    );
    app.post(&edit)
        .acting_as(&author)
        .json(json!({
            "version": "1", "status_history": [announced, closed]
        }))
        .await
        .assert_redirect_to(&path);
    assert_status_positions(&id, &[0, 1]).await?;
    assert_eq!(
        latest_changes(&id).await?,
        json!({"status_history": {
            "removed": [{"position": 1, "status": "operating", "began": "1980"}]
        }})
    );
    let corrected = json!({"status": "closed", "began": "2007-03"});
    app.post(&edit)
        .acting_as(&author)
        .json(json!({
            "version": "2", "status_history": [announced, corrected]
        }))
        .await
        .assert_redirect_to(&path);
    assert_eq!(
        latest_changes(&id).await?,
        json!({"status_history": {
            "changed": [{"position": 1, "from": closed, "to": corrected}]
        }})
    );
    app.post(&edit)
        .acting_as(&author)
        .json(json!({
            "version": "3", "status_history": [corrected, announced]
        }))
        .await
        .assert_redirect_to(&path);
    app.post(&edit)
        .acting_as(&author)
        .json(json!({
            "version": "4", "status_history": [corrected, announced]
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("errors.save.0", "This save changes nothing.");
    app.post(format!("{path}/country"))
        .acting_as(&author)
        .json(json!({
            "version": "4", "country": "FR"
        }))
        .await
        .assert_redirect_to(&path);
    assert_eq!(
        read_park(&app, &id).await["status_history"],
        json!([corrected, announced])
    );
    assert!(latest_changes(&id).await?.get("status_history").is_none());
    app.post(&edit)
        .acting_as(&author)
        .json(json!({
            "version": "5", "status_history": []
        }))
        .await
        .assert_redirect_to(&path);
    assert_eq!(read_park(&app, &id).await["status_history"], json!([]));
    app.assert_database_count("revisions", 7).await;
    Ok(())
}

async fn assert_status_positions(id: &str, expected: &[i32]) -> laravel::Result<()> {
    let rows = ParkStatusHistory::query()
        .filter(ParkStatusHistory::park_id.eq(Uuid::parse_str(id).unwrap()))
        .order_by(ParkStatusHistory::position)
        .get()
        .await?;
    assert_eq!(
        rows.iter().map(|row| row.position).collect::<Vec<_>>(),
        expected
    );
    Ok(())
}

#[laravel::test]
async fn invalid_statuses_and_dates_are_reported_beside_the_fields(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor().await?;
    let id = park(&app, &author).await;
    let edit = format!("/parks/{id}/status-history");
    let missing = app
        .post(&edit)
        .acting_as(&author)
        .json(json!({
            "version": "0", "status_history": [
                {"status": "invalid"}, {"status": null, "began": "1990"}, {}
            ]
        }))
        .await;
    missing.assert_unprocessable();
    let body: Value = serde_json::from_str(&missing.text()).unwrap();
    for field in [
        "status",
        "status_history[1].status",
        "status_history[2].status",
    ] {
        assert_eq!(body["errors"][field][0], "Choose a Status.");
    }
    let path = format!("/parks/{id}");
    app.post(&edit)
        .acting_as(&author)
        .from(&path)
        .json(json!({"version": "0", "status_history": [{}, {"began": "1990"}]}))
        .header("accept", "text/html, application/xhtml+xml")
        .header("x-inertia", "true")
        .await
        .assert_redirect_to(&path)
        .assert_redirect_back_with_errors(&[
            "status",
            "status_history[0].status",
            "status_history[1].status",
        ]);
    let unknown = app
        .post(&edit)
        .acting_as(&author)
        .json(json!({
            "version": "0", "status_history": [{"status": "open"}]
        }))
        .await;
    unknown.assert_unprocessable();
    let body: Value = serde_json::from_str(&unknown.text()).unwrap();
    assert!(
        body["errors"]["status"][0]
            .as_str()
            .unwrap()
            .starts_with("unknown variant `open`")
    );
    assert_eq!(
        body["errors"]["status_history[0].status"],
        body["errors"]["status"]
    );
    for value in [
        json!(null),
        json!([{"status": "operating", "begun": "1980"}]),
    ] {
        app.post(&edit)
            .acting_as(&author)
            .json(json!({
                "version": "0", "status_history": value
            }))
            .await
            .assert_unprocessable();
    }
    for date in [
        "80",
        "1980-4",
        "1980-04-4",
        "01980",
        "0000",
        "1980-00",
        "1980-13",
        "1980-04-00",
        "1980-04-31",
        "1981-02-29",
        "1900-02-29",
        "1980-04-04T00:00",
        "1980/04",
        "",
        " 1980",
    ] {
        let response = app
            .post(&edit)
            .acting_as(&author)
            .json(json!({
                "version": "0", "status_history": [{"status": "operating", "began": date}]
            }))
            .await;
        response.assert_unprocessable();
        let body: Value = serde_json::from_str(&response.text()).unwrap();
        assert_eq!(
            body["errors"]["began"][0],
            format!("{date:?} is not a Partial Date: use YYYY, YYYY-MM or YYYY-MM-DD")
        );
        assert_eq!(
            body["errors"]["status_history[0].began"],
            body["errors"]["began"]
        );
    }
    assert_eq!(read_park(&app, &id).await["status_history"], json!([]));
    app.assert_database_count("revisions", 1).await;
    Ok(())
}
