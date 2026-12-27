//! Public data Dump builder and publisher. See ADR 0011.

use std::borrow::Cow;

use laravel::db::{self, Json};
use laravel::model::create;
use laravel::storage::{self, Disk};
use laravel::str::{Uuid, uuid7};
use laravel::time::{Dates, Timestamp};
use schemars::{Schema, generate::SchemaSettings};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::http::resources::change::{ChangeRecord, safe_cursor};
use crate::http::resources::revision::{RevisionResource, dump_revisions};
use crate::models::{Dump, DumpFile, RecordType};

/// Named storage disk where public data Dumps are published.
pub const DUMP_DISK: &str = "s3";
/// Prefix holding the latest published Dump files.
pub const LATEST_PREFIX: &str = "latest";
/// Manifest filename within a Dump prefix.
pub const MANIFEST_NAME: &str = "manifest.json";
/// Licence and attribution filename within a Dump prefix.
pub const LICENCE_NAME: &str = "LICENSE.txt";

const DATA_LICENSE: &str = include_str!("../DATA_LICENSE");
pub(crate) const ATTRIBUTION: &str =
    "Contains information from Parks & Attractions Database (PADB), which is made available
here under the Open Database License (ODbL 1.0).";

/// Manifest describing a published Dump.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DumpManifest {
    /// RFC 3339 UTC timestamp when the snapshot was taken.
    pub created_at: String,
    /// Safe Change Feed cursor for this snapshot, or null when no safe change exists yet.
    pub cursor: Option<String>,
    /// Data formats included in this Dump (e.g. `["jsonl", "csv", "sql"]`).
    pub formats: Vec<String>,
    /// Licence identifier for the published data.
    pub licence: String,
    /// Path to the licence and attribution file on the Dump disk.
    pub licence_file: String,
    /// Published files and their byte sizes.
    pub files: Vec<DumpFile>,
}

struct StagedFile {
    name: String,
    format: &'static str,
    record_type: Option<&'static str>,
    bytes: Vec<u8>,
}

impl StagedFile {
    fn records(
        stem: &str,
        record_type: &'static str,
        records: &[Value],
        schema: &Schema,
    ) -> laravel::Result<[Self; 3]> {
        let columns = dump_columns(schema)?;
        Ok([
            Self {
                name: format!("{stem}.jsonl"),
                format: "jsonl",
                record_type: Some(record_type),
                bytes: to_jsonl(records)?,
            },
            Self {
                name: format!("{stem}.csv"),
                format: "csv",
                record_type: Some(record_type),
                bytes: to_csv(records, &columns)?,
            },
            Self {
                name: format!("{stem}.sql"),
                format: "sql",
                record_type: Some(record_type),
                bytes: to_sql(stem, records, &columns)?,
            },
        ])
    }
}

struct DumpSnapshot {
    id: Uuid,
    created_at: Timestamp,
    cursor: Option<String>,
    files: Vec<StagedFile>,
}

/// Returns the ODbL 1.0 licence and attribution text included with every Dump.
pub fn licence_text() -> String {
    format!(
        "Parks & Attractions Database (PADB) Public Data Dump\n\
         Licence: Open Database License (ODbL) 1.0\n\
         \n\
         Attribution:\n\
         {ATTRIBUTION}\n\
         \n\
         {DATA_LICENSE}"
    )
}

/// Builds a Dump from one repeatable-read snapshot and publishes it to the configured `s3` disk.
pub async fn build_and_publish() -> laravel::Result<Dump> {
    let disk = storage::disk(DUMP_DISK)?;
    Box::pin(build_and_publish_to(&disk)).await
}

/// Builds a Dump from one repeatable-read snapshot and publishes it to `disk`.
pub async fn build_and_publish_to(disk: &Disk) -> laravel::Result<Dump> {
    let snapshot = Box::pin(read_snapshot()).await?;
    let prefix = format!("runs/{}", snapshot.id);
    Box::pin(publish_snapshot(disk, snapshot, &prefix)).await
}

/// Builds a Dump and publishes it using an explicit staging prefix (useful for testing failed runs).
pub async fn build_and_publish_with_prefix(disk: &Disk, prefix: &str) -> laravel::Result<Dump> {
    let snapshot = Box::pin(read_snapshot()).await?;
    Box::pin(publish_snapshot(disk, snapshot, prefix)).await
}

async fn read_snapshot() -> laravel::Result<DumpSnapshot> {
    // See ADR 0011 and ADR 0024.
    db::transaction(async |tx| {
        tx.query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .statement()
            .await?;

        let created_at: Timestamp = laravel::now().into();
        let cursor = safe_cursor().await?;

        let mut files = Vec::with_capacity((RecordType::ALL.len() + 1) * 3 + 1);
        for record_type in RecordType::ALL {
            let records = ChangeRecord::load_all(record_type).await?;
            files.extend(StagedFile::records(
                record_type.dump_file_stem(),
                record_type.as_str(),
                &records,
                &ChangeRecord::schema(record_type),
            )?);
        }

        let revisions = dump_revisions()
            .await?
            .into_iter()
            .map(serde_json::to_value)
            .collect::<Result<Vec<_>, _>>()?;
        let revision_schema = SchemaSettings::default()
            .for_serialize()
            .into_generator()
            .into_root_schema_for::<RevisionResource>();
        files.extend(StagedFile::records(
            "revisions",
            "revision",
            &revisions,
            &revision_schema,
        )?);

        files.push(StagedFile {
            name: LICENCE_NAME.to_owned(),
            format: "txt",
            record_type: None,
            bytes: licence_text().into_bytes(),
        });

        Ok(DumpSnapshot {
            id: uuid7(),
            created_at,
            cursor,
            files,
        })
    })
    .await
}

async fn publish_snapshot(
    disk: &Disk,
    snapshot: DumpSnapshot,
    prefix: &str,
) -> laravel::Result<Dump> {
    let manifest_files: Vec<DumpFile> = snapshot
        .files
        .iter()
        .map(|file| DumpFile {
            path: format!("{LATEST_PREFIX}/{}", file.name),
            format: file.format.to_owned(),
            record_type: file.record_type.map(str::to_owned),
            size: file.bytes.len() as u64,
        })
        .collect();

    let manifest = DumpManifest {
        created_at: snapshot.created_at.format("%Y-%m-%dT%H:%M:%SZ"),
        cursor: snapshot.cursor.clone(),
        formats: ["jsonl", "csv", "sql"].map(str::to_owned).into(),
        licence: "ODbL-1.0".to_owned(),
        licence_file: format!("{LATEST_PREFIX}/{LICENCE_NAME}"),
        files: manifest_files.clone(),
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)?;

    // Stage every file under the new prefix before touching `latest/`.
    for file in &snapshot.files {
        disk.put(&format!("{prefix}/{}", file.name), file.bytes.as_slice())
            .await?;
    }
    let staged_manifest = format!("{prefix}/{MANIFEST_NAME}");
    disk.put(&staged_manifest, manifest_bytes.as_slice())
        .await?;

    // Replace the latest data files first, then the manifest last.
    for file in &snapshot.files {
        disk.copy(
            &format!("{prefix}/{}", file.name),
            &format!("{LATEST_PREFIX}/{}", file.name),
        )
        .await?;
    }
    disk.copy(
        &staged_manifest,
        &format!("{LATEST_PREFIX}/{MANIFEST_NAME}"),
    )
    .await?;

    let dump = create!(Dump {
        id: snapshot.id,
        created_at: snapshot.created_at,
        cursor: snapshot.cursor,
        files: Json(manifest_files),
    })
    .await?;

    let _ = disk.delete_directory(prefix).await;
    Ok(dump)
}

fn to_jsonl(items: &[Value]) -> laravel::Result<Vec<u8>> {
    let mut out = Vec::new();
    for item in items {
        serde_json::to_writer(&mut out, item)?;
        out.push(b'\n');
    }
    Ok(out)
}

struct DumpColumn<'a> {
    name: &'a str,
    sql_type: &'static str,
}

fn dump_columns(schema: &Schema) -> laravel::Result<Vec<DumpColumn<'_>>> {
    let columns = schema
        .get("properties")
        .and_then(Value::as_object)
        .ok_or_else(|| laravel::Error::msg("A public Dump view has no columns"))?;
    let mut columns: Vec<_> = columns
        .iter()
        .map(|(name, schema)| DumpColumn {
            name,
            sql_type: sql_type(schema),
        })
        .collect();
    columns.sort_unstable_by_key(|column| column.name);
    Ok(columns)
}

fn dump_record<'a>(
    item: &'a Value,
    columns: &[DumpColumn<'_>],
) -> laravel::Result<&'a Map<String, Value>> {
    let record = item
        .as_object()
        .ok_or_else(|| laravel::Error::msg("A public Dump record is not an object"))?;
    if let Some(key) = record.keys().find(|key| {
        columns
            .binary_search_by_key(&key.as_str(), |column| column.name)
            .is_err()
    }) {
        return Err(laravel::Error::msg(format!(
            "A public Dump record has no column for {key}"
        )));
    }
    Ok(record)
}

fn to_csv(items: &[Value], columns: &[DumpColumn<'_>]) -> laravel::Result<Vec<u8>> {
    let mut out = String::new();
    csv_row(&mut out, columns.iter().map(|column| column.name));

    for item in items {
        let record = dump_record(item, columns)?;
        csv_row(
            &mut out,
            columns.iter().map(|column| match record.get(column.name) {
                None | Some(Value::Null) => Cow::Borrowed(""),
                Some(Value::String(text)) => Cow::Borrowed(text.as_str()),
                Some(value) => Cow::Owned(value.to_string()),
            }),
        );
    }
    Ok(out.into_bytes())
}

fn csv_row(out: &mut String, cells: impl IntoIterator<Item = impl AsRef<str>>) {
    for (index, cell) in cells.into_iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let cell = cell.as_ref();
        if cell.contains([',', '"', '\r', '\n']) {
            out.push('"');
            out.push_str(&cell.replace('"', "\"\""));
            out.push('"');
        } else {
            out.push_str(cell);
        }
    }
    out.push_str("\r\n");
}

fn sql_type(schema: &Value) -> &'static str {
    let kind = match schema.get("type") {
        Some(Value::String(kind)) => Some(kind.as_str()),
        Some(Value::Array(kinds))
            if kinds.len() == 2 && kinds.iter().any(|kind| kind == "null") =>
        {
            kinds
                .iter()
                .filter_map(Value::as_str)
                .find(|kind| *kind != "null")
        }
        _ => None,
    };
    match kind {
        Some("string") => "text",
        Some("integer" | "number") => "numeric",
        Some("boolean") => "boolean",
        _ => "jsonb",
    }
}

fn to_sql(stem: &str, items: &[Value], columns: &[DumpColumn<'_>]) -> laravel::Result<Vec<u8>> {
    let table = sql_identifier(stem);
    let definitions = columns
        .iter()
        .map(|column| format!("    {} {}", sql_identifier(column.name), column.sql_type))
        .collect::<Vec<_>>()
        .join(",\n");
    let mut out = format!(
        "CREATE TABLE {table} (\n{definitions}\n);\n\nCOPY {table} FROM stdin WITH (ENCODING 'UTF8');\n"
    );

    for item in items {
        let record = dump_record(item, columns)?;
        for (index, column) in columns.iter().enumerate() {
            if index > 0 {
                out.push('\t');
            }
            match record.get(column.name) {
                None | Some(Value::Null) => out.push_str("\\N"),
                Some(Value::String(text)) if column.sql_type == "text" => copy_text(&mut out, text),
                Some(value) => copy_text(&mut out, &value.to_string()),
            }
        }
        out.push('\n');
    }
    out.push_str("\\.\n");
    Ok(out.into_bytes())
}

fn sql_identifier(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn copy_text(out: &mut String, text: &str) {
    for character in text.chars() {
        out.push_str(match character {
            '\\' => "\\\\",
            '\t' => "\\t",
            '\n' => "\\n",
            '\r' => "\\r",
            '\x08' => "\\b",
            '\x0c' => "\\f",
            '\x0b' => "\\v",
            _ => {
                out.push(character);
                continue;
            }
        });
    }
}
