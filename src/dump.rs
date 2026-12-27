//! Public data Dump builder and publisher. See ADR 0011.

use laravel::db::{self, Json};
use laravel::model::create;
use laravel::storage::{self, Disk};
use laravel::str::{Uuid, uuid7};
use laravel::time::{Dates, Timestamp};
use serde::{Deserialize, Serialize};

use crate::http::resources::change::{ChangeRecord, safe_cursor};
use crate::http::resources::revision::dump_revisions;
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
    /// Data formats included in this Dump (e.g. `["jsonl"]`).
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

        let mut files = Vec::with_capacity(RecordType::ALL.len() + 2);
        for record_type in RecordType::ALL {
            let records = ChangeRecord::load_all(record_type).await?;
            let bytes = to_jsonl(&records)?;
            files.push(StagedFile {
                name: format!("{}.jsonl", record_type.dump_file_stem()),
                format: "jsonl",
                record_type: Some(record_type.as_str()),
                bytes,
            });
        }

        let revisions = dump_revisions().await?;
        files.push(StagedFile {
            name: "revisions.jsonl".to_owned(),
            format: "jsonl",
            record_type: Some("revision"),
            bytes: to_jsonl(&revisions)?,
        });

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
        formats: vec!["jsonl".to_owned()],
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

fn to_jsonl<T: Serialize>(items: &[T]) -> laravel::Result<Vec<u8>> {
    let mut out = Vec::new();
    for item in items {
        serde_json::to_writer(&mut out, item)?;
        out.push(b'\n');
    }
    Ok(out)
}
