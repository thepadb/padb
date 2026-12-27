use laravel::db::Json;
use laravel::model::model;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// One file published as part of a Dump. See ADR 0011.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DumpFile {
    /// Path on the Dump storage disk (e.g. `latest/parks.jsonl`).
    pub path: String,
    /// File format (e.g. `jsonl`, `txt`).
    pub format: String,
    /// Record type represented by this file (`park`, `revision`, etc.), or null for non-record files like the licence.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record_type: Option<String>,
    /// File size in bytes.
    pub size: u64,
}

/// A published public data Dump. See ADR 0011.
#[model]
pub struct Dump {
    pub id: Uuid,
    pub created_at: Timestamp,
    pub cursor: Option<String>,
    pub files: Json<Vec<DumpFile>>,
}
