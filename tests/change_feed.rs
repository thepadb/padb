use std::collections::BTreeSet;
use std::time::Duration;

use app::models::{
    CURRENT_TERMS_VERSION, Change, Country, Park, ParkNameHistory, ParkSave, ParkSaveResult,
    RecordType, Revision, Role, User,
};
use laravel::db;
use laravel::hash::Password;
use laravel::model::create;
use laravel::str::{Uuid, uuid7};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use tokio::sync::oneshot;

#[path = "../database/migrations/2026_12_10_000031_add_change_feed.rs"]
mod add_change_feed;

#[derive(db::FromRow)]
struct Constraint {
    definition: String,
}

// The feed only shows committed changes, so these tests commit for real.

async fn user(username: &str, role: Role) -> laravel::Result<User> {
    create!(User {
        public_id: uuid7(),
        name: "",
        email: format!("{username}@example.com"),
        username,
        password: Password::from("a long test password"),
        role,
        review_passed_at: (role != Role::Contributor).then(laravel::now),
        email_verified_at: laravel::now(),
        terms_accepted_at: laravel::now(),
        terms_version: CURRENT_TERMS_VERSION,
    })
    .await
}

async fn save(app: &Application, author: &User, path: &str, body: Value) {
    app.post(path)
        .acting_as(author)
        .json(body)
        .await
        .assert_status(302);
}

async fn latest(app: &Application, record_type: RecordType) -> laravel::Result<Revision> {
    app.scope(async || {
        Ok(Revision::query()
            .filter(Revision::record_type.eq(record_type))
            .order_by(Revision::id.desc())
            .first()
            .await?
            .expect("a Revision"))
    })
    .await
}

async fn accept(app: &Application, reviewer: &User, revision: &Revision) {
    app.post(format!("/revisions/{}/accept", revision.id))
        .acting_as(reviewer)
        .form([("reason", "")])
        .await
        .assert_status(302);
}

async fn get(app: &Application, path: &str) -> Value {
    let response = app.get(path).await;
    response.assert_ok();
    serde_json::from_str(&response.text()).unwrap()
}

fn assert_tombstone(entry: &Value, id: &str, removed_at: &Value) {
    assert!(entry["changed_at"].as_str().unwrap().ends_with('Z'));
    assert!(entry["cursor"].as_str().is_some());
    assert!(removed_at.as_str().unwrap().ends_with('Z'));
    assert_eq!(
        entry,
        &json!({
            "cursor": entry["cursor"],
            "record_type": "park",
            "record_id": id,
            "changed_at": entry["changed_at"],
            "removed_at": removed_at,
        })
    );
}

/// Reads the feed once it holds `count` entries. Other tests' open transactions, anywhere in the
/// database server, hold new entries back until they end.
async fn feed(app: &Application, query: &str, count: usize) -> Value {
    for _ in 0..100 {
        let page = get(app, &format!("/api/v1/changes{query}")).await;
        if page["changes"].as_array().unwrap().len() >= count {
            assert_eq!(page["changes"].as_array().unwrap().len(), count, "{page}");
            return page;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!("the feed never held {count} entries");
}

fn ids(page: &Value) -> Vec<&str> {
    page["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| change["record_id"].as_str().unwrap())
        .collect()
}

fn assert_no_private_fields(value: &Value) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                assert!(
                    !matches!(
                        key.as_str(),
                        "email" | "user_id" | "contributor_id" | "ip" | "ip_address"
                    ),
                    "private field {key}"
                );
                assert_no_private_fields(value);
            }
        }
        Value::Array(values) => values.iter().for_each(assert_no_private_fields),
        Value::String(text) => assert!(!text.contains("@example.com"), "private value {text}"),
        _ => {}
    }
}

#[tokio::test]
async fn live_saves_and_accepts_add_entries_and_pending_saves_do_not() -> laravel::Result<()> {
    app::testing::with_truncated_database(async |app| {
        let trusted = app
            .scope(async || user("trusted", Role::TrustedContributor).await)
            .await?;
        let newcomer = app
            .scope(async || user("newcomer", Role::Contributor).await)
            .await?;
        let admin = app.scope(async || user("admin", Role::Admin).await).await?;
        app.get("/api/v1/changes")
            .await
            .assert_ok()
            .assert_json_path("changes", json!([]))
            .assert_json_path("next", Value::Null);

        save(
            app,
            &trusted,
            "/parks",
            json!({"name": "Live Park", "country": "GB-ENG"}),
        )
        .await;
        let live = latest(app, RecordType::Park).await?.record_id.to_string();
        let first = feed(app, "", 1).await;
        let entry = &first["changes"][0];
        assert_eq!(entry["record_type"], "park");
        assert_eq!(entry["record_id"], live);
        assert!(entry["changed_at"].as_str().unwrap().ends_with('Z'));
        assert_eq!(
            entry["record"],
            get(app, &format!("/api/v1/parks/{live}")).await
        );
        assert_eq!(entry.get("removed_at"), None);
        assert_eq!(first["next"], entry["cursor"]);
        let cursor = entry["cursor"].as_str().unwrap().to_owned();

        save(
            app,
            &newcomer,
            "/parks",
            json!({"name": "Pending Park", "country": "FR"}),
        )
        .await;
        let pending = latest(app, RecordType::Park).await?;
        app.assert_database_count("changes", 1).await;
        accept(app, &admin, &pending).await;
        let second = feed(app, &format!("?after={cursor}"), 1).await;
        let id = pending.record_id.to_string();
        assert_eq!(ids(&second), [id.as_str()]);
        assert_eq!(
            second["changes"][0]["record"],
            get(app, &format!("/api/v1/parks/{id}")).await
        );
        let cursor = second["next"].as_str().unwrap().to_owned();

        app.post(format!("/parks/{live}/name"))
            .acting_as(&newcomer)
            .form([
                ("name", "Renamed"),
                ("operation", "rename"),
                ("version", "0"),
            ])
            .await
            .assert_status(302);
        app.assert_database_count("changes", 2).await;
        app.get(format!("/api/v1/changes?after={cursor}"))
            .await
            .assert_ok()
            .assert_json_path("changes", json!([]))
            .assert_json_path("next", cursor.as_str());
        accept(app, &admin, &latest(app, RecordType::Park).await?).await;
        let third = feed(app, &format!("?after={cursor}"), 1).await;
        assert_eq!(third["changes"][0]["record"]["name"], "Renamed");

        // Every entry shows the record as it is now.
        let all = feed(app, "", 3).await;
        assert_eq!(all["changes"][0]["record"]["name"], "Renamed");
        assert_no_private_fields(&all);

        app.command(&format!("delete-park {live} --as admin --reason Copyright"))
            .await
            .assert_successful();
        let all = feed(app, "", 4).await;
        for index in [0, 2, 3] {
            let entry = &all["changes"][index];
            assert_eq!(entry.get("record"), None);
            assert!(entry["removed_at"].as_str().unwrap().ends_with('Z'));
        }
        let removed = app.get(format!("/api/v1/parks/{live}")).await;
        removed.assert_status(410);
        assert_tombstone(&all["changes"][3], &live, &removed.json()["removed_at"]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn rejecting_a_live_edit_publishes_the_reverted_park_but_rejecting_a_pending_edit_does_not()
-> laravel::Result<()> {
    app::testing::with_truncated_database(async |app| {
        let author = app
            .scope(async || user("author", Role::TrustedContributor).await)
            .await?;
        let newcomer = app
            .scope(async || user("newcomer", Role::Contributor).await)
            .await?;
        let moderator = app
            .scope(async || user("moderator", Role::Moderator).await)
            .await?;
        save(
            app,
            &author,
            "/parks",
            json!({"name": "Live Park", "country": "GB-ENG"}),
        )
        .await;
        let park = latest(app, RecordType::Park).await?.record_id.to_string();
        let change_country = format!("/parks/{park}/country");
        app.post(&change_country)
            .acting_as(&author)
            .form([("country", "FR"), ("version", "0")])
            .await
            .assert_status(302);
        let edit = latest(app, RecordType::Park).await?;
        app.post(&change_country)
            .acting_as(&newcomer)
            .form([("country", "DE"), ("version", "1")])
            .await
            .assert_status(302);
        let pending = latest(app, RecordType::Park).await?;
        let before = feed(app, "", 2).await;
        assert_eq!(before["changes"][1]["record"]["country"], "FR");
        let cursor = before["next"].as_str().unwrap();
        let query = format!("?after={cursor}");

        app.post(format!("/revisions/{}/reject", pending.id))
            .acting_as(&moderator)
            .form([("reason", "Pending edit")])
            .await
            .assert_redirect_to("/review");
        app.get(format!("/api/v1/changes{query}"))
            .await
            .assert_ok()
            .assert_json_path("changes", json!([]))
            .assert_json_path("next", cursor);

        app.post(format!("/revisions/{}/reject", edit.id))
            .acting_as(&moderator)
            .form([("reason", "Wrong country")])
            .await
            .assert_redirect_to("/review?tab=recent");
        let after = feed(app, &query, 1).await;
        assert_eq!(ids(&after), [park.as_str()]);
        let entry = &after["changes"][0];
        assert_eq!(entry["record"]["country"], "GB-ENG");
        assert_eq!(
            entry["record"],
            get(app, &format!("/api/v1/parks/{park}")).await
        );
        assert_eq!(entry.get("removed_at"), None);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn deleting_a_park_that_was_never_public_leaves_it_out_of_the_feed() -> laravel::Result<()> {
    app::testing::with_truncated_database(async |app| {
        let newcomer = app
            .scope(async || user("newcomer", Role::Contributor).await)
            .await?;
        let admin = app.scope(async || user("admin", Role::Admin).await).await?;
        save(
            app,
            &newcomer,
            "/parks",
            json!({"name": "Pending Park", "country": "GB-ENG"}),
        )
        .await;
        let pending = latest(app, RecordType::Park).await?.record_id;
        app.command(&format!("delete-park {pending} --as admin"))
            .await
            .assert_successful();
        app.get(format!("/api/v1/parks/{pending}"))
            .await
            .assert_not_found();

        save(
            app,
            &admin,
            "/parks",
            json!({"name": "Live Park", "country": "GB-ENG"}),
        )
        .await;
        let live = latest(app, RecordType::Park).await?.record_id.to_string();
        assert_eq!(ids(&feed(app, "", 1).await), [live.as_str()]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn deleting_a_seeded_park_with_only_a_pending_edit_publishes_a_tombstone()
-> laravel::Result<()> {
    app::testing::with_truncated_database(async |app| {
        let (park, newcomer) = app
            .scope(async || {
                user("admin", Role::Admin).await?;
                let newcomer = user("newcomer", Role::Contributor).await?;
                let park = create!(Park {
                    name: "Seeded Park",
                    country: "GB-ENG"
                })
                .await?;
                create!(ParkNameHistory {
                    park_id: park.id,
                    position: 0,
                    name: "Seeded Park"
                })
                .await?;
                create!(Change {
                    record_type: RecordType::Park,
                    record_id: park.id,
                    changed_at: laravel::now(),
                })
                .await?;
                Ok::<_, laravel::Error>((park.id.to_string(), newcomer))
            })
            .await?;
        let live = feed(app, "", 1).await;
        assert_eq!(live["changes"][0]["record"]["name"], "Seeded Park");
        let cursor = live["next"].as_str().unwrap();
        app.post(format!("/parks/{park}/country"))
            .acting_as(&newcomer)
            .form([("country", "FR"), ("version", "0")])
            .await
            .assert_status(302);
        assert!(latest(app, RecordType::Park).await?.accepted_at.is_none());

        app.command(&format!("delete-park {park} --as admin"))
            .await
            .assert_successful();
        let deleted = feed(app, &format!("?after={cursor}"), 1).await;
        let entry = &deleted["changes"][0];
        assert_tombstone(entry, &park, &entry["changed_at"]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn removal_and_a_later_delete_each_publish_only_a_tombstone() -> laravel::Result<()> {
    app::testing::with_truncated_database(async |app| {
        let author = app
            .scope(async || user("author", Role::TrustedContributor).await)
            .await?;
        let moderator = app
            .scope(async || user("moderator", Role::Moderator).await)
            .await?;
        app.scope(async || user("admin", Role::Admin).await).await?;
        save(
            app,
            &author,
            "/parks",
            json!({"name": "Erased Park", "country": "GB-ENG"}),
        )
        .await;
        let creation = latest(app, RecordType::Park).await?;
        let park = creation.record_id.to_string();
        let live = feed(app, "", 1).await;
        let cursor = live["next"].as_str().unwrap();
        let reject = format!("/revisions/{}/reject", creation.id);
        app.post(&reject)
            .acting_as(&author)
            .form([("reason", "Duplicate")])
            .await
            .assert_status(403);
        app.post(&reject)
            .acting_as(&moderator)
            .form([("reason", "Duplicate")])
            .await
            .assert_redirect_to("/review?tab=recent");
        let removed = app.get(format!("/api/v1/parks/{park}")).await;
        removed.assert_status(410);
        let removed_at = &removed.json()["removed_at"];
        let removal = feed(app, &format!("?after={cursor}"), 1).await;
        assert_tombstone(&removal["changes"][0], &park, removed_at);
        let cursor = removal["next"].as_str().unwrap();

        for _ in 0..2 {
            app.command(&format!("delete-park {park} --as admin --reason Copyright"))
                .await
                .assert_successful();
        }
        let deletion = feed(app, &format!("?after={cursor}"), 1).await;
        assert_tombstone(&deletion["changes"][0], &park, removed_at);
        let all = feed(app, "", 3).await;
        for entry in all["changes"].as_array().unwrap() {
            assert_tombstone(entry, &park, removed_at);
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn an_entry_held_by_an_open_transaction_appears_after_the_readers_cursor()
-> laravel::Result<()> {
    app::testing::with_truncated_database(async |app| {
        let author = app
            .scope(async || user("trusted", Role::TrustedContributor).await)
            .await?;
        save(
            app,
            &author,
            "/parks",
            json!({"name": "Held Park", "country": "GB-ENG"}),
        )
        .await;
        let held = latest(app, RecordType::Park).await?.record_id;
        let cursor = feed(app, "", 1).await["next"].as_str().unwrap().to_owned();
        let (saved, when_saved) = oneshot::channel();
        let (release, released) = oneshot::channel();

        let holder = app.scope(async || {
            db::transaction(async |_| {
                let edit = ParkSave::ChangeCountry(Country::try_from(String::from("FR")).unwrap());
                let result = Park::save_revision(Some((held, 0)), author.id, edit).await?;
                assert!(matches!(result, ParkSaveResult::Saved(_)));
                saved.send(()).unwrap();
                released.await.unwrap();
                Ok(())
            })
            .await
        });
        let reader = async {
            when_saved.await.unwrap();
            save(
                app,
                &author,
                "/parks",
                json!({"name": "Later Park", "country": "GB-ENG"}),
            )
            .await;
            let later = latest(app, RecordType::Park).await?.record_id;
            app.get(format!("/api/v1/changes?after={cursor}"))
                .await
                .assert_ok()
                .assert_json_path("changes", json!([]))
                .assert_json_path("next", cursor.as_str());
            release.send(()).unwrap();
            Ok::<_, laravel::Error>(later)
        };
        let (holder, later) = tokio::join!(Box::pin(holder), Box::pin(reader));
        holder?;

        let page = feed(app, &format!("?after={cursor}"), 2).await;
        assert_eq!(ids(&page), [held.to_string(), later?.to_string()]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn pages_follow_the_api_list_rules() -> laravel::Result<()> {
    app::testing::with_truncated_database(async |app| {
        let author = app
            .scope(async || user("trusted", Role::TrustedContributor).await)
            .await?;
        save(
            app,
            &author,
            "/parks",
            json!({"name": "Park", "country": "GB-ENG"}),
        )
        .await;
        let park = latest(app, RecordType::Park).await?.record_id;
        app.scope(async || {
            for _ in 0..100 {
                create!(Change {
                    record_type: RecordType::Park,
                    record_id: park,
                    changed_at: laravel::now()
                })
                .await?;
            }
            Ok::<_, laravel::Error>(())
        })
        .await?;
        let all = feed(app, "?limit=100", 100).await;
        let default = feed(app, "", 50).await;
        assert_eq!(
            default["changes"],
            json!(all["changes"].as_array().unwrap()[..50])
        );
        let one = feed(app, "?limit=1", 1).await;
        let cursor = one["next"].as_str().unwrap();
        let following = feed(app, &format!("?limit=1&after={cursor}"), 1).await;
        assert_eq!(following["changes"][0], all["changes"][1]);
        let end = all["next"].as_str().unwrap();
        let last = feed(app, &format!("?after={end}"), 1).await;
        let end = last["next"].as_str().unwrap();
        app.get(format!("/api/v1/changes?after={end}"))
            .await
            .assert_ok()
            .assert_json_path("changes", json!([]))
            .assert_json_path("next", end);

        for query in [
            "after=nonsense",
            "after=0000000000000000000000000000000A",
            "after=0000000000000000ffffffffffffffff",
            "after=",
            "limit=",
            "limit=0",
            "limit=101",
            "limit=two",
            "limit=1&limit=1",
            &format!("after={end}&after={end}"),
        ] {
            app.get(format!("/api/v1/changes?{query}"))
                .await
                .assert_status(400);
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn every_record_type_the_changes_table_allows_is_rendered() -> laravel::Result<()> {
    app::testing::with_truncated_database(async |app| {
        let author = app
            .scope(async || user("trusted", Role::TrustedContributor).await)
            .await?;
        let allowed: Vec<Constraint> = app
            .scope(async || {
                db::query!(
                    "SELECT pg_get_constraintdef(oid) AS definition FROM pg_constraint
                     WHERE conrelid = 'changes'::regclass AND conname = 'changes_record_type_check'"
                )
                .select_as()
                .await
            })
            .await?;
        let allowed: BTreeSet<&str> = allowed[0]
            .definition
            .split('\'')
            .skip(1)
            .step_by(2)
            .collect();

        let mut records = Vec::new();
        let mut create = async |record_type, form: &str, detail: &str, body| {
            save(app, &author, form, body).await;
            let id = latest(app, record_type).await?.record_id;
            records.push((id, format!("/api/v1/{detail}/{id}")));
            Ok::<Uuid, laravel::Error>(id)
        };
        let park = create(
            RecordType::Park,
            "/parks",
            "parks",
            json!({"name": "Park", "country": "GB-ENG"}),
        )
        .await?;
        let resort = create(
            RecordType::Resort,
            "/resorts",
            "resorts",
            json!({"name": "Resort", "country": "GB-ENG"}),
        )
        .await?;
        create(
            RecordType::Hotel,
            &format!("/resorts/{resort}/hotels"),
            "hotels",
            json!({"name": "Hotel"}),
        )
        .await?;
        create(
            RecordType::District,
            &format!("/resorts/{resort}/districts"),
            "districts",
            json!({"name": "District"}),
        )
        .await?;
        let manufacturer = create(
            RecordType::Manufacturer,
            "/manufacturers",
            "manufacturers",
            json!({"name": "Manufacturer"}),
        )
        .await?;
        create(
            RecordType::Ride,
            "/rides",
            "rides",
            json!({"name": "Ride", "park": park, "category": "dark"}),
        )
        .await?;
        create(
            RecordType::RideModel,
            "/ride-models",
            "ride-models",
            json!({"name": "Model", "manufacturer": manufacturer}),
        )
        .await?;
        create(
            RecordType::Operator,
            "/operators",
            "operators",
            json!({"name": "Operator"}),
        )
        .await?;
        for (record_type, path) in [
            (RecordType::Show, "shows"),
            (RecordType::MeetAndGreet, "meet-and-greets"),
            (RecordType::WalkThrough, "walk-throughs"),
            (RecordType::Restaurant, "restaurants"),
            (RecordType::Shop, "shops"),
        ] {
            create(
                record_type,
                &format!("/{path}"),
                path,
                json!({"name": "Placed", "park": park}),
            )
            .await?;
        }
        create(
            RecordType::Event,
            "/events",
            "events",
            json!({"name": "Event", "park": park, "season": "easter"}),
        )
        .await?;

        let page = feed(app, "?limit=100", records.len()).await;
        let mut rendered = BTreeSet::new();
        for (entry, (id, detail)) in page["changes"].as_array().unwrap().iter().zip(&records) {
            assert_eq!(entry["record_id"], id.to_string());
            assert_eq!(entry["record"], get(app, detail).await, "{detail}");
            rendered.insert(entry["record_type"].as_str().unwrap());
        }
        assert_eq!(rendered, allowed);
        assert_no_private_fields(&page);

        let disk = app
            .scope(async || laravel::storage::fake(app::dump::DUMP_DISK))
            .await?;
        let dump = app.scope(app::dump::build_and_publish).await?;
        let mut dump_rendered = BTreeSet::new();
        for file in &dump.files.0 {
            let Some(record_type) = file.record_type.as_deref() else {
                continue;
            };
            if record_type == "revision" || file.format != "jsonl" {
                continue;
            }
            let content = disk.get(&file.path).await?;
            let text = std::str::from_utf8(&content)?;
            for line in text.lines().filter(|line| !line.is_empty()) {
                let value: Value = serde_json::from_str(line)?;
                assert_no_private_fields(&value);
                let id = value["id"].as_str().unwrap();
                let detail = records
                    .iter()
                    .find(|(rec_id, _)| rec_id.to_string() == id)
                    .map(|(_, detail)| detail.as_str())
                    .unwrap_or_else(|| panic!("unexpected record {id} in {}", file.path));
                assert_eq!(value, get(app, detail).await, "dump {detail}");
                dump_rendered.insert(record_type.to_owned());
            }
        }
        let allowed_owned: BTreeSet<String> = allowed.iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(dump_rendered, allowed_owned);
        Ok(())
    })
    .await
}

#[laravel::test]
async fn the_migration_adds_one_change_per_existing_park(_app: Application) -> laravel::Result<()> {
    let mut parks = BTreeSet::new();
    for name in ["First", "Second"] {
        let park = create!(Park {
            id: uuid7(),
            name,
            country: "GB-ENG",
        })
        .await?;
        parks.insert(park.id);
    }
    db::default_connection()?
        .query("ALTER TABLE changes DROP COLUMN transaction_id, DROP COLUMN changed_at")
        .statement()
        .await?;
    db::transaction(async |tx| add_change_feed::migrate(tx).await).await?;

    // A release from before this migration can still write rows.
    db::default_connection()?
        .query("INSERT INTO changes (record_type, record_id) SELECT 'resort', gen_random_uuid()")
        .statement()
        .await?;

    let changes = Change::query()
        .filter(Change::record_type.eq(RecordType::Park))
        .get()
        .await?;
    assert_eq!(changes.len(), 2);
    assert_eq!(
        changes
            .iter()
            .map(|change| change.record_id)
            .collect::<BTreeSet<_>>(),
        parks
    );
    Ok(())
}
