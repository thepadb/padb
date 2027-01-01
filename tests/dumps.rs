#![recursion_limit = "256"]

use std::collections::HashSet;
use std::fmt::Write;
use std::process::Stdio;
use std::time::Duration;

use app::dump::{
    DUMP_DISK, DumpManifest, LATEST_PREFIX, LICENCE_NAME, MANIFEST_NAME,
    build_and_publish_with_prefix,
};
use app::models::{
    Area, CURRENT_TERMS_VERSION, Country, Dump, Park, ParkSave, ParkSaveResult, RecordType,
    Revision, Role, User,
};
use laravel::config::database::Source;
use laravel::db;
use laravel::hash::Password;
use laravel::model::create;
use laravel::storage;
use laravel::str::uuid7;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio::sync::oneshot;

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

async fn save_park(app: &Application, author: &User, name: &str) {
    app.post("/parks")
        .acting_as(author)
        .json(json!({"name": name, "country": "GB-ENG"}))
        .await
        .assert_status(302);
}

async fn latest_revision(app: &Application, record_type: RecordType) -> laravel::Result<Revision> {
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

async fn get(app: &Application, path: &str) -> Value {
    let response = app.get(path).await;
    response.assert_ok();
    serde_json::from_str(&response.text()).unwrap()
}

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

fn parse_jsonl(bytes: &[u8]) -> Vec<Value> {
    let text = std::str::from_utf8(bytes).expect("JSONL should be valid UTF-8");
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_str(line).expect("each JSONL line should be valid JSON"))
        .collect()
}

fn collect_keys(value: &Value, keys: &mut HashSet<String>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                keys.insert(k.clone());
                collect_keys(v, keys);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_keys(item, keys);
            }
        }
        _ => {}
    }
}

#[tokio::test]
async fn dump_publishes_jsonl_files_manifest_licence_cursor_and_db_record() -> laravel::Result<()> {
    app::testing::with_truncated_database(async |app| {
        let disk = app.scope(async || storage::fake(DUMP_DISK)).await?;

        let trusted = app
            .scope(async || user("dump_trusted", Role::TrustedContributor).await)
            .await?;
        let regular = app
            .scope(async || user("dump_regular", Role::Contributor).await)
            .await?;
        let moderator = app
            .scope(async || user("dump_mod", Role::Moderator).await)
            .await?;
        let _admin = app
            .scope(async || user("dump_admin", Role::Admin).await)
            .await?;

        // 1. Live Park (must appear in parks.jsonl matching GET /api/v1/parks/{id}).
        save_park(app, &trusted, "Alton Towers").await;
        let live_park_id = latest_revision(app, RecordType::Park).await?.record_id;

        // 2. Removed Park (rejected creation -> must NOT appear in parks.jsonl).
        save_park(app, &trusted, "Camelot Theme Park").await;
        let removed_rev = latest_revision(app, RecordType::Park).await?;
        app.post(format!("/revisions/{}/reject", removed_rev.id))
            .acting_as(&moderator)
            .form([("reason", "Duplicate")])
            .await
            .assert_redirect_to("/review?tab=recent");

        // 3. Deleted Park (erased -> must NOT appear in parks.jsonl; erased revision has no erased data or author).
        save_park(app, &trusted, "Secret Erased Park").await;
        let deleted_park_id = latest_revision(app, RecordType::Park).await?.record_id;
        app.command(&format!(
            "delete-park {deleted_park_id} --as dump_admin --reason Copyright"
        ))
        .await
        .assert_successful();

        // 4. Pending Park (never accepted -> must NOT appear in parks.jsonl or revisions.jsonl).
        save_park(app, &regular, "Unreviewed Pending Park").await;

        // Wait until all 5 committed Changes are safely visible before running the Dump.
        let _ = feed(app, "", 5).await;

        // Publish via the Admin console command.
        app.command("dumps:publish").await.assert_successful();

        // Verify the Dump row in the `dumps` database table.
        let dumps = app.scope(async || Dump::query().get().await).await?;
        assert_eq!(dumps.len(), 1);
        let dump = &dumps[0];

        // Verify manifest.json structure, formats, licence, cursor, and exact file sizes.
        let manifest_path = format!("{LATEST_PREFIX}/{MANIFEST_NAME}");
        assert!(disk.exists(&manifest_path).await?);
        let manifest: DumpManifest = serde_json::from_slice(&disk.get(&manifest_path).await?)?;
        assert_eq!(manifest.formats, ["jsonl", "csv", "sql"]);
        assert_eq!(manifest.licence, "ODbL-1.0");
        assert_eq!(
            manifest.licence_file,
            format!("{LATEST_PREFIX}/{LICENCE_NAME}")
        );
        assert_eq!(manifest.cursor, dump.cursor);
        assert!(manifest.cursor.is_some());
        assert_eq!(manifest.files, dump.files.0);

        for file in &manifest.files {
            let content = disk.get(&file.path).await?;
            assert_eq!(
                content.len() as u64,
                file.size,
                "manifest size should match stored file size for {}",
                file.path
            );
        }

        // Verify LICENSE.txt carries ODbL 1.0 licence and PADB attribution text.
        let licence_bytes = disk.get(&manifest.licence_file).await?;
        let licence_text = std::str::from_utf8(&licence_bytes)?;
        assert!(licence_text.contains("Open Database License (ODbL) 1.0"));
        assert!(licence_text.contains("Parks & Attractions Database (PADB)"));
        assert!(licence_text.contains("Attribution:"));

        // Verify parks.jsonl matches GET /api/v1/parks/{id} and omits Removed, Deleted, and Pending Parks.
        let parks_bytes = disk.get(&format!("{LATEST_PREFIX}/parks.jsonl")).await?;
        let parks = parse_jsonl(&parks_bytes);
        assert_eq!(parks.len(), 1);
        let api_park = get(app, &format!("/api/v1/parks/{live_park_id}")).await;
        assert_eq!(parks[0], api_park);

        let parks_text = std::str::from_utf8(&parks_bytes)?;
        assert!(!parks_text.contains("Camelot Theme Park"));
        assert!(!parks_text.contains("Secret Erased Park"));
        assert!(!parks_text.contains("Unreviewed Pending Park"));

        let parks_csv = disk.get(&format!("{LATEST_PREFIX}/parks.csv")).await?;
        let parks_csv = std::str::from_utf8(&parks_csv)?;
        assert!(parks_csv.contains("Alton Towers"));
        assert!(!parks_csv.contains("Camelot Theme Park"));
        assert!(!parks_csv.contains("Secret Erased Park"));
        assert!(!parks_csv.contains("Unreviewed Pending Park"));

        let parks_sql = disk.get(&format!("{LATEST_PREFIX}/parks.sql")).await?;
        let parks_sql = std::str::from_utf8(&parks_sql)?;
        assert!(parks_sql.contains("Alton Towers"));
        assert!(!parks_sql.contains("Camelot Theme Park"));
        assert!(!parks_sql.contains("Secret Erased Park"));
        assert!(!parks_sql.contains("Unreviewed Pending Park"));

        // Verify revisions.jsonl uses public usernames only and omits erased data and private fields.
        let revisions_bytes = disk
            .get(&format!("{LATEST_PREFIX}/revisions.jsonl"))
            .await?;
        let revisions = parse_jsonl(&revisions_bytes);
        let revisions_text = std::str::from_utf8(&revisions_bytes)?;

        assert!(revisions_text.contains("dump_trusted"));
        assert!(revisions_text.contains("dump_admin"));
        assert!(!revisions_text.contains("@example.com"));
        assert!(!revisions_text.contains(&trusted.public_id.to_string()));
        assert!(!revisions_text.contains(&regular.public_id.to_string()));
        assert!(!revisions_text.contains(&moderator.public_id.to_string()));
        assert!(!revisions_text.contains("Secret Erased Park"));
        assert!(!revisions_text.contains("Unreviewed Pending Park"));

        let erased_rows: Vec<&Value> = revisions
            .iter()
            .filter(|r| r["erased_at"].is_string())
            .collect();
        assert!(!erased_rows.is_empty());
        for erased in erased_rows {
            assert!(erased["author"].is_null());
            assert!(erased["created_at"].is_null());
            assert_eq!(erased["erased_by"], Value::String("dump_admin".to_owned()));
            assert_eq!(erased["state"], Value::String("rejected".to_owned()));
        }

        let mut all_keys = HashSet::new();
        for value in parks.iter().chain(revisions.iter()) {
            collect_keys(value, &mut all_keys);
        }
        for forbidden in [
            "email",
            "password",
            "user_id",
            "author_id",
            "erased_by_id",
            "changes",
            "session_version",
            "ip_address",
        ] {
            assert!(
                !all_keys.contains(forbidden),
                "Dump JSONL leaked private field `{forbidden}`"
            );
        }

        // Verify the safe Change Feed cursor catches up cleanly from the Dump.
        let cursor = manifest.cursor.unwrap();
        app.get(format!("/api/v1/changes?after={cursor}"))
            .await
            .assert_ok()
            .assert_json_path("changes", json!([]))
            .assert_json_path("next", cursor.as_str());

        save_park(app, &trusted, "Thorpe Park").await;
        let after_park_id = latest_revision(app, RecordType::Park).await?.record_id;
        let catchup = feed(app, &format!("?after={cursor}"), 1).await;
        assert_eq!(catchup["changes"][0]["record_type"], "park");
        assert_eq!(
            catchup["changes"][0]["record_id"],
            after_park_id.to_string()
        );
        Ok(())
    })
    .await
}

async fn psql(database_url: &str, script: &str) -> laravel::Result<String> {
    let mut child = Command::new("psql")
        .args(["-XqAt", "-v", "ON_ERROR_STOP=1"])
        .arg("--dbname")
        .arg(database_url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().expect("psql stdin is piped");
    let (written, output) = tokio::join!(
        async move { stdin.write_all(script.as_bytes()).await },
        child.wait_with_output(),
    );
    let output = output?;
    if !output.status.success() {
        return Err(laravel::Error::msg(format!(
            "psql failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    written?;
    Ok(String::from_utf8(output.stdout).expect("psql output is UTF-8"))
}

#[tokio::test]
async fn dump_sql_loads_into_a_fresh_database_and_matches_jsonl() -> laravel::Result<()> {
    app::testing::with_truncated_database(async |app| {
        let disk = app.scope(async || storage::fake(DUMP_DISK)).await?;
        let trusted = app
            .scope(async || user("sql_trusted", Role::TrustedContributor).await)
            .await?;
        let name = "Parc de l'Été\tGate\r\n\\.\n\\N \"North\"";
        save_park(app, &trusted, name).await;
        let park_id = latest_revision(app, RecordType::Park).await?.record_id;
        app.scope(async || {
            create!(Area {
                park_id,
                name: "Main Gate",
            })
            .await
        })
        .await?;

        app.scope(app::dump::build_and_publish).await?;
        let manifest: DumpManifest = serde_json::from_slice(
            &disk
                .get(&format!("{LATEST_PREFIX}/{MANIFEST_NAME}"))
                .await?,
        )?;
        let types = RecordType::ALL
            .into_iter()
            .map(|record_type| (record_type.dump_file_stem(), record_type.as_str()))
            .chain([("revisions", "revision")]);
        assert_eq!(
            manifest
                .files
                .iter()
                .filter(|file| file.format == "sql")
                .count(),
            RecordType::ALL.len() + 1,
        );
        let private_fields = [
            "email",
            "password",
            "user_id",
            "author_id",
            "author_public_id",
            "contributor_id",
            "erased_by_id",
            "changes",
            "session_version",
            "ip_address",
        ];
        let mut script = String::new();
        let mut expected = Vec::new();
        for (table, record_type) in types {
            let path = format!("{LATEST_PREFIX}/{table}.sql");
            assert!(manifest.files.iter().any(|file| {
                file.path == path
                    && file.format == "sql"
                    && file.record_type.as_deref() == Some(record_type)
            }));
            let bytes = disk.get(&path).await?;
            let sql = std::str::from_utf8(&bytes)?;
            assert!(sql.lines().any(|line| line.starts_with("CREATE TABLE ")));
            assert!(
                sql.lines()
                    .any(|line| line.starts_with("COPY ") && line.contains(" FROM stdin"))
            );
            for forbidden in private_fields {
                assert!(
                    !sql.contains(&format!("\"{forbidden}\"")),
                    "{path} leaked {forbidden}"
                );
            }
            assert!(
                !sql.contains("@example.com"),
                "{path} leaked a private email"
            );
            assert!(
                !sql.contains(&trusted.public_id.to_string()),
                "{path} leaked an author ID"
            );
            script.push_str(sql);
            writeln!(
                script,
                "SELECT coalesce(json_agg(row_to_json(t) ORDER BY t.id), '[]') FROM \"{table}\" t;",
            )
            .unwrap();
            let rows = parse_jsonl(&disk.get(&format!("{LATEST_PREFIX}/{table}.jsonl")).await?);
            expected.push((table, rows));
        }

        let config = &app.config().database;
        let Source::Url(source) = &config.connections[&config.default].source else {
            panic!("SQL Dump import test needs a PostgreSQL DATABASE_URL");
        };
        let database = format!("padb_dump_sql_{}", uuid7().simple());
        let mut target = reqwest::Url::parse(source).expect("valid source database URL");
        target.set_path(&database);
        psql(
            source,
            &format!("CREATE DATABASE {database} TEMPLATE template0;\n"),
        )
        .await?;
        let output = psql(target.as_str(), &script).await;
        psql(source, &format!("DROP DATABASE {database};\n")).await?;
        let output = output?;
        let imported = parse_jsonl(output.as_bytes());
        assert_eq!(imported.len(), expected.len());
        let mut keys = HashSet::new();
        for ((table, mut rows), loaded) in expected.into_iter().zip(imported) {
            let loaded = loaded.as_array().expect("results are JSON arrays");
            assert_eq!(loaded.len(), rows.len(), "{table} row count");
            rows.sort_by_cached_key(|row| row["id"].as_str().unwrap().to_owned());
            assert_eq!(loaded, &rows, "{table} SQL rows differ from JSONL");
            for row in loaded {
                collect_keys(row, &mut keys);
            }
            if table == "parks" {
                assert_eq!(loaded[0]["name"], name);
            }
        }
        for forbidden in private_fields {
            assert!(!keys.contains(forbidden), "SQL Dump leaked {forbidden}");
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn dump_publishes_csv_from_public_views_including_empty_record_types() -> laravel::Result<()>
{
    app::testing::with_truncated_database(async |app| {
        let disk = app.scope(async || storage::fake(DUMP_DISK)).await?;
        let trusted = app
            .scope(async || user("csv_trusted", Role::TrustedContributor).await)
            .await?;
        let name = "Park, \"North\"\nGate";
        app.post("/parks")
            .acting_as(&trusted)
            .json(json!({
                "name": name,
                "country": "GB-ENG",
                "status": "operating",
                "began": "1980"
            }))
            .await
            .assert_status(302);
        let park_id = latest_revision(app, RecordType::Park).await?.record_id;
        app.scope(async || {
            create!(Area {
                park_id,
                name: "North Gate",
            })
            .await
        })
        .await?;

        let dump = app.scope(app::dump::build_and_publish).await?;
        let manifest: DumpManifest =
            serde_json::from_slice(&disk.get(&format!("{LATEST_PREFIX}/{MANIFEST_NAME}")).await?)?;
        assert_eq!(manifest.files, dump.files.0);
        assert_eq!(
            manifest.files.iter().filter(|file| file.format == "csv").count(),
            RecordType::ALL.len() + 1,
        );
        for record_type in RecordType::ALL {
            let path = format!("{LATEST_PREFIX}/{}.csv", record_type.dump_file_stem());
            assert!(manifest.files.iter().any(|file| {
                file.path == path
                    && file.format == "csv"
                    && file.record_type.as_deref() == Some(record_type.as_str())
            }));
            if record_type != RecordType::Park {
                let csv = disk.get(&path).await?;
                let header = std::str::from_utf8(&csv)?.strip_suffix("\r\n").unwrap();
                assert!(header.split(',').any(|field| field == "id"), "{path}");
                assert!(!header.contains(['\r', '\n']), "{path} has more than its header");
            }
        }

        let park = get(app, &format!("/api/v1/parks/{park_id}")).await;
        assert_eq!(park["name"], name);
        let json_cell = |field: &str| format!("\"{}\"", park[field].to_string().replace('"', "\"\""));
        let parks_csv = disk.get(&format!("{LATEST_PREFIX}/parks.csv")).await?;
        assert_eq!(
            std::str::from_utf8(&parks_csv)?,
            format!(
                "areas,country,id,name,name_history,operator_history,resort,status_history\r\n{},GB-ENG,{park_id},\"Park, \"\"North\"\"\nGate\",{},[],,{}\r\n",
                json_cell("areas"),
                json_cell("name_history"),
                json_cell("status_history"),
            ),
        );

        let path = format!("{LATEST_PREFIX}/revisions.csv");
        assert!(manifest.files.iter().any(|file| {
            file.path == path
                && file.format == "csv"
                && file.record_type.as_deref() == Some("revision")
        }));
        let revisions = disk.get(&path).await?;
        let revisions = std::str::from_utf8(&revisions)?;
        let (header, row) = revisions.split_once("\r\n").unwrap();
        assert_eq!(
            header,
            "author,created_at,erased_at,erased_by,id,record,rejected_reason,state,superseded_fields,withdrawn"
        );
        assert!(row.starts_with("csv_trusted,"));
        assert!(row.ends_with(",accepted,[],false\r\n"));
        assert_eq!(revisions.lines().count(), 2);
        assert!(!revisions.contains("@example.com"));
        assert!(!revisions.contains(&trusted.public_id.to_string()));
        for forbidden in ["contributor_id", "user_id", "password", "email", "changes", "ip_address"] {
            assert!(!row.contains(&format!("\"\"{forbidden}\"\"")));
        }

        Ok(())
    })
    .await
}

#[tokio::test]
async fn dump_records_safe_cursor_before_open_transaction() -> laravel::Result<()> {
    app::testing::with_truncated_database(async |app| {
        let _disk = app.scope(async || storage::fake(DUMP_DISK)).await?;
        let author = app
            .scope(async || user("snap_trusted", Role::TrustedContributor).await)
            .await?;

        save_park(app, &author, "Held Park").await;
        let held = latest_revision(app, RecordType::Park).await?.record_id;
        let _ = feed(app, "", 1).await;

        let (saved, when_saved) = oneshot::channel();
        let (release, released) = oneshot::channel();

        let holder = Box::pin(app.scope(async || {
            db::transaction(async |_| {
                let edit = ParkSave::ChangeCountry(Country::try_from(String::from("FR")).unwrap());
                let result = Park::save_revision(Some((held, 0)), author.id, edit).await?;
                assert!(matches!(result, ParkSaveResult::Saved(_)));
                saved.send(()).unwrap();
                released.await.unwrap();
                Ok(())
            })
            .await
        }));

        let publisher = async {
            when_saved.await.unwrap();
            save_park(app, &author, "Concurrent Park").await;
            let later = latest_revision(app, RecordType::Park).await?.record_id;

            // Publish the Dump while `holder` is still open.
            let dump = app.scope(app::dump::build_and_publish).await?;
            let cursor = dump.cursor.expect("safe cursor should point to Held Park");
            release.send(()).unwrap();
            Ok::<_, laravel::Error>((cursor, later))
        };

        let ((), (cursor, later)) = tokio::try_join!(holder, publisher)?;

        // Following the Change Feed from the Dump's safe cursor returns BOTH the held edit and the concurrent save.
        let page = feed(app, &format!("?after={cursor}"), 2).await;
        let ids: Vec<&str> = page["changes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["record_id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, [held.to_string().as_str(), later.to_string().as_str()]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn failed_dump_run_leaves_previous_dump_in_place() -> laravel::Result<()> {
    app::testing::with_truncated_database(async |app| {
        let disk = app.scope(async || storage::fake(DUMP_DISK)).await?;
        let trusted = app
            .scope(async || user("fail_trusted", Role::TrustedContributor).await)
            .await?;

        save_park(app, &trusted, "First Stable Park").await;
        let first_park_id = latest_revision(app, RecordType::Park).await?.record_id;
        let _ = feed(app, "", 1).await;

        app.command("dumps:publish").await.assert_successful();
        let first_dumps = app.scope(async || Dump::query().get().await).await?;
        assert_eq!(first_dumps.len(), 1);
        let first_dump_id = first_dumps[0].id;

        let prev_parks = disk.get(&format!("{LATEST_PREFIX}/parks.jsonl")).await?;
        let prev_parks_csv = disk.get(&format!("{LATEST_PREFIX}/parks.csv")).await?;
        let prev_parks_sql = disk.get(&format!("{LATEST_PREFIX}/parks.sql")).await?;
        let prev_revisions = disk
            .get(&format!("{LATEST_PREFIX}/revisions.jsonl"))
            .await?;
        let prev_licence = disk.get(&format!("{LATEST_PREFIX}/{LICENCE_NAME}")).await?;
        let prev_manifest = disk
            .get(&format!("{LATEST_PREFIX}/{MANIFEST_NAME}"))
            .await?;

        // Save a second Park, then make staging fail mid-run by placing a directory at the staged revisions path.
        save_park(app, &trusted, "Second Failing Park").await;
        disk.make_directory("runs/failing/revisions.jsonl").await?;

        let err = app
            .scope(async || build_and_publish_with_prefix(&disk, "runs/failing").await)
            .await;
        assert!(
            err.is_err(),
            "Dump run should fail when a staged write fails"
        );

        // Confirm files were written under the new prefix before the failure occurred.
        assert!(disk.exists("runs/failing/parks.jsonl").await?);
        assert!(disk.exists("runs/failing/parks.csv").await?);
        assert!(disk.exists("runs/failing/parks.sql").await?);

        // Confirm every file in `latest/` and the manifest remain identical to the previous Dump.
        assert_eq!(
            disk.get(&format!("{LATEST_PREFIX}/parks.jsonl")).await?,
            prev_parks
        );
        assert_eq!(
            disk.get(&format!("{LATEST_PREFIX}/parks.csv")).await?,
            prev_parks_csv
        );
        assert_eq!(
            disk.get(&format!("{LATEST_PREFIX}/parks.sql")).await?,
            prev_parks_sql
        );
        assert_eq!(
            disk.get(&format!("{LATEST_PREFIX}/revisions.jsonl"))
                .await?,
            prev_revisions
        );
        assert_eq!(
            disk.get(&format!("{LATEST_PREFIX}/{LICENCE_NAME}")).await?,
            prev_licence
        );
        assert_eq!(
            disk.get(&format!("{LATEST_PREFIX}/{MANIFEST_NAME}"))
                .await?,
            prev_manifest
        );

        // Confirm the `dumps` table still has only the first successful Dump.
        let dumps = app.scope(async || Dump::query().get().await).await?;
        assert_eq!(dumps.len(), 1);
        assert_eq!(dumps[0].id, first_dump_id);
        assert!(std::str::from_utf8(&prev_parks)?.contains(&first_park_id.to_string()));
        Ok(())
    })
    .await
}
