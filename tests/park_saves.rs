use app::models::{Country, Park, ParkSave, ParkSaveResult, Revision, SYSTEM_USERNAME, User};
use laravel::db;
use laravel::hash::Password;
use laravel::model::create;
use laravel::str;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

async fn contributor() -> laravel::Result<User> {
    create!(User {
        public_id: str::uuid7(),
        name: "",
        email: "editor@example.com",
        username: "Editor",
        email_verified_at: laravel::now(),
        password: Password::from("a long test password"),
        terms_accepted_at: laravel::now(),
        review_passed_at: laravel::now(),
        terms_version: "2026-12-01",
    })
    .await
}

#[laravel::test]
async fn park_saves_distinguish_unsupported_edits_from_incomplete_onboarding(
    _app: Application,
) -> laravel::Result<()> {
    let author = contributor().await?;
    let edit = || ParkSave::ChangeCountry(Country::try_from(String::from("GB-ENG")).unwrap());
    assert!(matches!(
        Park::save_revision(None, i64::MAX, edit()).await?,
        ParkSaveResult::NotOnboarded
    ));
    assert!(matches!(
        Park::save_revision(None, author.id, edit()).await?,
        ParkSaveResult::UnsupportedEdit
    ));
    Ok(())
}

#[laravel::test]
async fn a_contributor_can_create_and_rename_a_park(app: Application) -> laravel::Result<()> {
    let author = contributor().await?;
    let creation = app
        .post("/parks")
        .acting_as(&author)
        .form([("name", "First Park"), ("country", "GB-ENG")])
        .await;
    let location = creation.header("location").unwrap();
    let id = location.strip_prefix("/parks/").unwrap().get(..36).unwrap();
    creation.assert_redirect_to(location);
    app.assert_database_count("changes", 1).await;
    let revision = Revision::query().first().await?.unwrap();
    assert_eq!(revision.contributor_id, author.id);
    assert_eq!(
        serde_json::to_value(&revision.changes.0).unwrap(),
        json!({
            "name": {"from": null, "to": "First Park"},
            "country": {"from": null, "to": "GB-ENG"},
            "name_history": {"added": [{"position": 0, "name": "First Park", "first_used": null}]}
        })
    );

    app.post(format!("/parks/{id}/name"))
        .acting_as(&author)
        .form([
            ("name", "Second Park"),
            ("operation", "rename"),
            ("version", "0"),
        ])
        .await
        .assert_redirect_to(format!("/parks/{id}"));
    app.post(format!("/parks/{id}/name"))
        .acting_as(&author)
        .form([
            ("name", "Second Park Resort"),
            ("operation", "correct"),
            ("version", "1"),
        ])
        .await
        .assert_redirect_to(format!("/parks/{id}"));
    app.post(format!("/parks/{id}/country"))
        .acting_as(&author)
        .form([("country", "FR"), ("version", "2")])
        .await
        .assert_redirect_to(format!("/parks/{id}"));

    app.get(format!("/api/v1/parks/{id}"))
        .await
        .assert_ok()
        .assert_json_path("name", "Second Park Resort")
        .assert_json_path("country", "FR")
        .assert_json_path(
            "name_history",
            json!([
                { "name": "First Park", "first_used": null },
                { "name": "Second Park Resort", "first_used": null }
            ]),
        );

    let page = app
        .get(format!("/api/v1/parks/{id}/revisions?limit=2"))
        .await;
    page.assert_ok()
        .assert_json_count_at("revisions", 2)
        .assert_json_path("revisions.0.record.type", "park")
        .assert_json_path("revisions.0.record.name", "Second Park Resort")
        .assert_json_path("revisions.0.author", "Editor")
        .assert_json_path("revisions.0.state", "accepted");
    let page: Value = serde_json::from_str(&page.text()).unwrap();
    let cursor = page["next"].as_str().unwrap();
    assert_eq!(page["revisions"][1]["id"], cursor);
    assert!(page["revisions"][0]["id"].as_str().unwrap() > cursor);
    let revisions = Revision::query().order_by(Revision::id).get().await?;
    assert_eq!(revisions.len(), 4);
    assert!(
        revisions
            .iter()
            .all(|revision| revision.contributor_id == author.id)
    );
    assert_eq!(
        serde_json::to_value(&revisions[1].changes.0).unwrap(),
        json!({
            "name": {"from": "First Park", "to": "Second Park"},
            "name_history": {"added": [{"position": 1, "name": "Second Park", "first_used": null}]}
        })
    );
    assert_eq!(
        serde_json::to_value(&revisions[3].changes.0).unwrap(),
        json!({
            "country": {"from": "GB-ENG", "to": "FR"}
        })
    );
    app.assert_database_count("changes", 4).await;
    app.post(format!("/parks/{id}/country"))
        .acting_as(&author)
        .form([("country", "IE"), ("version", "3")])
        .await
        .assert_redirect_to(format!("/parks/{id}"));
    app.get(format!("/api/v1/parks/{id}/revisions?after={cursor}"))
        .await
        .assert_ok()
        .assert_json_count_at("revisions", 2)
        .assert_json_path("next", Value::Null);
    Ok(())
}

#[laravel::test]
async fn the_first_status_is_public_and_recorded_in_the_creation_revision(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor().await?;
    for (fields, expected, changes) in [
        (
            json!({ "status": "operating", "began": "1980-07" }),
            json!([{ "status": "operating", "began": "1980-07" }]),
            json!({ "added": [{ "position": 0, "status": "operating", "began": "1980-07" }] }),
        ),
        (
            json!({ "status": "sbno" }),
            json!([{ "status": "sbno", "began": null }]),
            json!({ "added": [{ "position": 0, "status": "sbno", "began": null }] }),
        ),
        (json!({ "began": null }), json!([]), Value::Null),
        (json!({}), json!([]), Value::Null),
    ] {
        let mut body = json!({ "name": "First Park", "country": "GB-ENG" });
        body.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        let response = app.post("/parks").acting_as(&author).json(body).await;
        response.assert_redirect();
        let id = response
            .header("location")
            .unwrap()
            .strip_prefix("/parks/")
            .unwrap()
            .get(..36)
            .unwrap();
        app.get(format!("/api/v1/parks/{id}"))
            .await
            .assert_ok()
            .assert_json_path("status_history", expected);
        let revision = Revision::query()
            .filter(Revision::record_id.eq(laravel::str::Uuid::parse_str(id).unwrap()))
            .first()
            .await?
            .unwrap();
        assert_eq!(
            serde_json::to_value(&revision.changes.0).unwrap()["status_history"],
            changes
        );
    }
    Ok(())
}

#[laravel::test]
async fn a_first_status_date_requires_a_status(app: Application) -> laravel::Result<()> {
    let author = contributor().await?;
    app.post("/parks")
        .acting_as(&author)
        .json(json!({"name": "First Park", "country": "GB-ENG", "began": "1980"}))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "errors.status.0",
            "Choose the Status that began then, or clear the date.",
        );
    app.assert_database_count("parks", 0).await;
    app.assert_database_count("revisions", 0).await;
    Ok(())
}

#[laravel::test]
async fn a_bad_first_status_date_does_not_create_a_park(app: Application) -> laravel::Result<()> {
    let author = contributor().await?;
    let response = app.post("/parks").acting_as(&author)
        .json(json!({"name": "First Park", "country": "GB-ENG", "status": "operating", "began": "1980-13"}))
        .await;
    response
        .assert_unprocessable()
        .assert_json_count_at("errors.began", 1);
    app.assert_database_count("parks", 0).await;
    app.assert_database_count("revisions", 0).await;
    Ok(())
}

#[laravel::test]
async fn roll_back_a_park_save_if_any_write_fails(app: Application) -> laravel::Result<()> {
    let author = contributor().await?;
    let creation = app
        .post("/parks")
        .acting_as(&author)
        .form([("name", "First Park"), ("country", "GB-ENG")])
        .await;
    let id = creation
        .header("location")
        .unwrap()
        .strip_prefix("/parks/")
        .unwrap()
        .get(..36)
        .unwrap();
    for (add, remove) in [
        (
            "ALTER TABLE parks ADD CONSTRAINT refuse_save CHECK (name <> 'Second Park') NOT VALID",
            "ALTER TABLE parks DROP CONSTRAINT refuse_save",
        ),
        (
            "ALTER TABLE revisions ADD CONSTRAINT refuse_save CHECK (false) NOT VALID",
            "ALTER TABLE revisions DROP CONSTRAINT refuse_save",
        ),
        (
            "ALTER TABLE changes ADD CONSTRAINT refuse_save CHECK (false) NOT VALID",
            "ALTER TABLE changes DROP CONSTRAINT refuse_save",
        ),
        (
            "ALTER TABLE park_name_histories ADD CONSTRAINT refuse_save CHECK (false) NOT VALID",
            "ALTER TABLE park_name_histories DROP CONSTRAINT refuse_save",
        ),
    ] {
        db::default_connection()?.query(add).statement().await?;
        app.post("/parks")
            .acting_as(&author)
            .json(json!({"name": "Second Park", "country": "GB-ENG"}))
            .await
            .assert_status(500);
        app.post(format!("/parks/{id}/name"))
            .acting_as(&author)
            .json(json!({"name": "Second Park", "operation": "rename", "version": "0"}))
            .await
            .assert_status(500);
        app.get(format!("/api/v1/parks/{id}"))
            .await
            .assert_ok()
            .assert_json_path("name", "First Park");
        app.assert_database_count("revisions", 1).await;
        app.assert_database_count("changes", 1).await;
        app.assert_database_count("parks", 1).await;
        app.assert_database_count("park_name_histories", 1).await;
        db::default_connection()?.query(remove).statement().await?;
    }
    Ok(())
}

#[tokio::test]
async fn system_commands_use_the_same_revision_log_and_report_batch_errors() -> laravel::Result<()>
{
    app::testing::with_truncated_database(async |app| {
        use laravel::config::database::Source;
        use std::{io::Write, process::{Command, Stdio}};
        app.scope(async || create!(User {
            name: "",
            username: SYSTEM_USERNAME,
            public_id: str::uuid7()
        }).await).await?;
        let config = &app.config().database;
        let Source::Url(url) = &config.connections[&config.default].source else { unreachable!() };
        let run = |args: &[&str], input: Value| {
            let mut child = Command::new(env!("CARGO_BIN_EXE_padb"))
                .args(args).env("APP_ENV", "testing").env("DATABASE_URL", url)
                .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
            child.stdin.take().unwrap().write_all(input.to_string().as_bytes()).unwrap();
            child.wait_with_output().unwrap()
        };
        let parse = |output: std::process::Output| {
            assert!(output.status.success(), "{:?}", output);
            serde_json::from_slice::<Value>(&output.stdout).unwrap()
        };
        let refusal = |output: std::process::Output, expected: &str| {
            assert!(!output.status.success());
            let message = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(message.contains(expected) || stdout.contains(expected), "{message} {stdout}");
        };
        let first = json!({"name_history":[{"name":"First Park"}],"country":"GB-ENG"});
        let second = json!({"name_history":[{"name":"Second Park"}],"country":"FR"});
        refusal(run(&["create-park"], json!({
            "name_history":[{"name":"Dated Park","first_use":"1994"}],"country":"GB-ENG"
        })), "name_history[0].first_use: unknown field `first_use`");
        refusal(run(&["create-park"], json!([first, {"country":"ZZ","name_history":[{"name":"Invalid"}]}])), "[1].country");
        app.assert_database_count("parks", 0).await;
        refusal(run(&["create-park"], json!([first, {"country":"GB-ENG","name_history":[{"name":" "}]} ,second])), "[1]: name_history");
        app.assert_database_count("parks", 1).await;
        let batch = parse(run(&["create-park"], json!([first, second])));
        assert_eq!(batch.as_array().unwrap().len(), 2);
        let single = parse(run(&["create-park"], json!({"name_history":[{"name":" First Park "}],"country":"GB-ENG"})));
        assert_eq!(single["name"], " First Park ");
        let author = app.scope(contributor).await?;
        let single_id = single["id"].as_str().unwrap();
        app.post(format!("/parks/{single_id}/name")).acting_as(&author)
            .header("Accept", "application/json")
            .form([("name", " First Park "), ("operation", "correct"), ("version", "0")])
            .await.assert_unprocessable()
            .assert_json_path("errors.save.0", "This save changes nothing.");
        app.get(format!("/api/v1/parks/{single_id}")).await.assert_ok()
            .assert_json_path("name", " First Park ");
        app.get(format!("/api/v1/parks/{single_id}/revisions")).await.assert_ok()
            .assert_json_count_at("revisions", 1);
        let id = batch[0]["id"].as_str().unwrap();
        let update = parse(run(&["update-park", id], json!({"name_history":[{"name":"Updated Park"}],"country":"IE"})));
        assert_eq!(update["country"], "IE");
        for (input, field) in [
            (json!({"name_history":null,"country":"FR"}), "name_history"),
            (json!({"name_history":[{"name":"Refused Park"}],"country":null}), "country"),
            (json!({"name_hsitory":[{"name":"Refused Park"}],"country":"FR"}), "name_hsitory"),
            (json!({"name_history":[{"name":"Dated Park","first_use":"1994"}],"country":"FR"}), "name_history[0].first_use: unknown field `first_use`"),
        ] {
            refusal(run(&["update-park", id], input), field);
        }
        for country in ["", "gb", "G", "GBR", "826", "XX", "UK"] {
            refusal(run(&["update-park", id], json!({
                "name_history":[{"name":"Refused Park"}],"country":country
            })), "country");
        }
        for name in ["", "   ", "\t\n"] {
            refusal(run(&["update-park", id], json!({
                "name_history":[{"name":name}],"country":"FR"
            })), "name_history[0].name");
        }
        app.get(format!("/api/v1/parks/{id}")).await.assert_ok()
            .assert_json_path("name", "Updated Park")
            .assert_json_path("country", "IE");
        app.assert_database_count("revisions", 5).await;
        app.assert_database_count("changes", 5).await;
        let unknown = run(&["unknown-park-command"], json!({}));
        let message = String::from_utf8_lossy(&unknown.stderr);
        assert_eq!(unknown.status.code(), Some(2));
        for text in [
            "unknown-park-command",
            "delete-park",
            "Commands:",
            "create-park",
            "update-park",
            "set-role",
        ] {
            assert!(message.contains(text), "{message}");
        }
        refusal(run(&["update-park", "nope"], json!({})), "is not a Park ID");
        refusal(run(&["update-park", &str::uuid7().to_string()], json!({"country":"IE"})), "Park not found");
        app.get(format!("/api/v1/parks/{id}/revisions")).await.assert_ok()
            .assert_json_count_at("revisions", 2)
            .assert_json_path("revisions.0.author", "system")
            .assert_json_path("revisions.1.author", "system");
        app.scope(async || {
            let revisions = Revision::query().order_by(Revision::id).get().await?;
            assert_eq!(serde_json::to_value(&revisions.last().unwrap().changes.0).unwrap(), json!({
                "name": {"from": "First Park", "to": "Updated Park"},
                "country": {"from": "GB-ENG", "to": "IE"},
                "name_history": {"changed": [{"position": 0, "from": {"name": "First Park", "first_used": null}, "to": {"name": "Updated Park", "first_used": null}}]}
            }));
            Ok(())
        }).await
    }).await
}

#[laravel::test]
async fn the_public_api_validates_revision_requests_and_does_not_take_saves(app: Application) {
    let id = str::uuid7();
    let path = format!("/api/v1/parks/{id}/revisions");
    app.get(&path).await.assert_not_found();
    app.get("/api/v1/parks/not-an-id/revisions")
        .await
        .assert_status(400);
    for query in ["limit=0", "limit=101", "limit=ten", "after=nope"] {
        app.get(format!("{path}?{query}")).await.assert_status(400);
    }
    for (query, error) in [
        ("after=", "\"\" is not a cursor"),
        (
            "limit=",
            "limit must be a whole number from 1 to 100, not \"\"",
        ),
        (
            "limit=1&limit=2",
            "Failed to deserialize query string: duplicate field `limit`",
        ),
    ] {
        app.get(format!("{path}?{query}"))
            .await
            .assert_status(400)
            .assert_json_path("error", error);
    }
    assert!(matches!(
        app.post(format!("/api/v1/parks/{id}"))
            .json(json!({"country": "IE"}))
            .await
            .status()
            .as_u16(),
        404 | 405
    ));
}

#[laravel::test]
async fn park_writes_require_onboarding_and_valid_fields(app: Application) -> laravel::Result<()> {
    app.get("/parks/new")
        .await
        .assert_redirect_to("/sign-in?redirect=%2Fparks%2Fnew");
    let author = contributor().await?;
    let newcomer = create!(User {
        public_id: str::uuid7(),
        name: "",
        email: "new@example.com",
        username: "Newcomer",
    })
    .await?;
    app.post("/parks")
        .acting_as(&newcomer)
        .form([("name", "New Park"), ("country", "GB-ENG")])
        .await
        .assert_redirect_to("/welcome?redirect=%2Fparks");
    let older = create!(User {
        public_id: str::uuid7(),
        name: "",
        email: "older@example.com",
        username: "Older",
        password: Password::from("a long test password"),
        terms_accepted_at: laravel::now(),
        terms_version: "old",
    })
    .await?;
    app.post("/parks")
        .acting_as(&older)
        .json(json!({"name": "New Park", "country": "GB-ENG"}))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "errors.save.0",
            "Accept the current contributor terms before saving.",
        );
    app.post("/parks")
        .acting_as(&author)
        .json(json!({"name": "  ", "country": "ZZ"}))
        .await
        .assert_unprocessable()
        .assert_json_path("errors.name.0", "Enter the Park’s name.")
        .assert_json_path("errors.country.0", "Choose the Park’s country.");
    app.assert_database_empty("parks").await;
    app.assert_database_empty("revisions").await;
    for data in [
        json!({"name": null, "country": "GB-ENG"}),
        json!({"name": "Park", "country": null}),
    ] {
        app.post("/parks")
            .acting_as(&author)
            .json(data)
            .await
            .assert_unprocessable();
    }
    assert!(
        !app.post("/parks")
            .acting_as(&author)
            .json(json!({"name": "Park", "country": "GB-ENG", "unknown": true}))
            .await
            .status()
            .is_success()
    );
    app.assert_database_empty("parks").await;
    Ok(())
}

#[laravel::test]
async fn invalid_updates_leave_the_park_and_its_revision_log_unchanged(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor().await?;
    let creation = app
        .post("/parks")
        .acting_as(&author)
        .form([("name", "First Park"), ("country", "GB-ENG")])
        .await;
    let location = creation.header("location").unwrap();
    let name = format!("{location}/name");
    let country = format!("{location}/country");

    for value in [Value::Null, json!(""), json!("   "), json!("\t\n")] {
        app.post(&name)
            .acting_as(&author)
            .json(json!({"name": value, "operation": "correct", "version": "0"}))
            .await
            .assert_unprocessable()
            .assert_json_path("errors.name.0", "Enter the Park’s name.");
    }
    for value in [
        Value::Null,
        json!(""),
        json!("gb"),
        json!("G"),
        json!("GBR"),
        json!("826"),
        json!("XX"),
        json!("UK"),
    ] {
        app.post(&country)
            .acting_as(&author)
            .json(json!({"country": value, "version": "0"}))
            .await
            .assert_unprocessable()
            .assert_json_path("errors.country.0", "Choose the Park’s country.");
    }
    for (path, payload) in [
        (
            &name,
            json!({"name": "Second Park", "operation": "rename", "version": "0", "name_hsitory": []}),
        ),
        (
            &country,
            json!({"country": "IE", "version": "0", "name_hsitory": []}),
        ),
    ] {
        let response = app.post(path).acting_as(&author).json(payload).await;
        assert!(response.status().is_client_error(), "{}", response.text());
    }
    let id = location.strip_prefix("/parks/").unwrap().get(..36).unwrap();
    app.get(format!("/api/v1/parks/{id}"))
        .await
        .assert_ok()
        .assert_json_path("name", "First Park")
        .assert_json_path("country", "GB-ENG")
        .assert_json_path(
            "name_history",
            json!([{"name": "First Park", "first_used": null}]),
        );
    app.assert_database_count("revisions", 1).await;
    app.assert_database_count("changes", 1).await;
    Ok(())
}

#[laravel::test]
async fn unchanged_and_unknown_park_saves_are_refused(app: Application) -> laravel::Result<()> {
    let author = contributor().await?;
    let creation = app
        .post("/parks")
        .acting_as(&author)
        .form([("name", "First Park"), ("country", "GB-ENG")])
        .await;
    let path = format!("{}/country", creation.header("location").unwrap());
    app.post(path)
        .acting_as(&author)
        .json(json!({"country": "GB-ENG", "version": "0"}))
        .await
        .assert_unprocessable()
        .assert_json_path("errors.save.0", "This save changes nothing.");
    app.post(format!("/parks/{}/country", str::uuid7()))
        .acting_as(&author)
        .json(json!({"country": "IE", "version": "0"}))
        .await
        .assert_not_found();
    app.assert_database_count("revisions", 1).await;
    Ok(())
}

#[tokio::test]
async fn concurrent_saves_at_the_same_version_refuse_one_of_them() -> laravel::Result<()> {
    app::testing::with_truncated_database(async |app| {
        let transaction_app = app;
        let owner = app.scope(contributor).await?;
        let creation = app
            .post("/parks")
            .acting_as(&owner)
            .form([("name", "First Park"), ("country", "GB-ENG")])
            .await;
        creation.assert_redirect();
        let id = creation
            .header("location")
            .unwrap()
            .strip_prefix("/parks/")
            .unwrap()
            .get(..36)
            .unwrap();
        let path = format!("/parks/{id}/country");

        let (first_has_lock, first_locked) = tokio::sync::oneshot::channel();
        let (release_lock, lock_released) = tokio::sync::oneshot::channel();
        let held = transaction_app.scope(async || {
            let connection = db::default_connection()?.outside_transaction();
            connection
                .transaction(async |tx| {
                    tx.query("SELECT id FROM parks WHERE id = CAST($1 AS uuid) FOR UPDATE")
                        .bind(id)
                        .select()
                        .await?;
                    first_has_lock.send(()).unwrap();
                    lock_released.await.unwrap();
                    Ok::<_, laravel::Error>(())
                })
                .await
        });
        let changes = async {
            first_locked.await.unwrap();
            let requests = async {
                tokio::join!(
                    app.post(&path)
                        .acting_as(&owner)
                        .json(json!({"country": "FR", "version": "0"})),
                    app.post(&path)
                        .acting_as(&owner)
                        .json(json!({"country": "IE", "version": "0"})),
                )
            };
            tokio::pin!(requests);
            tokio::select! {
                _ = &mut requests => panic!("saves finished before the row lock was released"),
                _ = tokio::time::sleep(std::time::Duration::from_millis(100)) => {
                    release_lock.send(()).unwrap();
                }
            }
            requests.await
        };
        let (held, (first, second)) = tokio::join!(held, changes);
        held?;
        let (saved, stale, country) = if first.header("location").is_some() {
            (first, second, "FR")
        } else {
            (second, first, "IE")
        };
        saved.assert_redirect_to(format!("/parks/{id}"));
        stale.assert_unprocessable().assert_json_path(
            "errors.save.0",
            "This Park changed while you were editing. Reload the page and try again.",
        );
        app.get(format!("/api/v1/parks/{id}"))
            .await
            .assert_ok()
            .assert_json_path("country", country);
        app.get(format!("/api/v1/parks/{id}/revisions"))
            .await
            .assert_ok()
            .assert_json_count_at("revisions", 2);
        Ok(())
    })
    .await
}
