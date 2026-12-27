//! Public Dump downloads. See ADR 0011.

use laravel::head::{self, Head};
use laravel::inertia::Page;
use laravel::storage;
use laravel::time::Dates;
use schemars::JsonSchema;
use serde::Serialize;

use crate::dump::{ATTRIBUTION, DUMP_DISK};
use crate::models::Dump;

#[derive(Serialize, JsonSchema, typegen::Page)]
pub struct DataProps {
    attribution: &'static str,
    dump: Option<DumpView>,
}

#[derive(Serialize, JsonSchema)]
struct DumpView {
    created_at: String,
    cursor: Option<String>,
    files: Vec<DumpFileView>,
}

#[derive(Serialize, JsonSchema)]
struct DumpFileView {
    name: String,
    url: String,
    size: u64,
}

pub async fn show() -> laravel::Result<Page> {
    let dump = match Dump::query()
        .order_by(Dump::created_at.desc())
        .order_by(Dump::id.desc())
        .first()
        .await?
    {
        Some(dump) => Some(dump_view(dump).await?),
        None => None,
    };
    head::merge(Head::new().title("Data"));
    Ok(typegen::render(DataProps {
        attribution: ATTRIBUTION,
        dump,
    }))
}

async fn dump_view(dump: Dump) -> laravel::Result<DumpView> {
    let disk = storage::disk(DUMP_DISK)?;
    let mut files = Vec::with_capacity(dump.files.0.len());
    for file in dump.files.0 {
        let name = file
            .path
            .rsplit_once('/')
            .map_or(file.path.as_str(), |(_, name)| name)
            .to_owned();
        files.push(DumpFileView {
            name,
            url: disk.url(&file.path).await?,
            size: file.size,
        });
    }
    Ok(DumpView {
        created_at: dump.created_at.format("%Y-%m-%dT%H:%M:%SZ"),
        cursor: dump.cursor,
        files,
    })
}
