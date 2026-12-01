//! Saves as the system Contributor, for imports and seeding: only in-process, from `padb-api system`, never over HTTP. See ADR 0013 and ADR 0014

use serde::de::DeserializeOwned;
use sqlx::PgPool;

use crate::contributor::ContributorId;
use crate::error::ApiError;
use crate::parks::{self, ParkId};

/// How to call `padb-api system`.
const USAGE: &str =
    "padb-api system create-park < park.json\npadb-api system update-park <id> < update.json";

/// Runs the `padb-api system` command `args` with `input`, the JSON it reads, returning the saved record as JSON, or
/// what went wrong.
///
/// * `create-park` saves `input` as a new Park, as `POST /parks` takes it.
/// * `update-park <id>` saves `input` to the Park `id`, as `PATCH /parks/{id}` takes it.
pub async fn run(db: &PgPool, args: &[String], input: &str) -> Result<String, String> {
    let park = match args {
        [command] if command == "create-park" => {
            parks::save_new_park(db, ContributorId::SYSTEM, read(input)?).await
        }
        [command, id] if command == "update-park" => {
            let id: ParkId = id.parse().map_err(|_| format!("{id:?} is not a Park ID"))?;
            parks::save_park_update(db, ContributorId::SYSTEM, id, read(input)?).await
        }
        _ => return Err(format!("unknown command; use one of:\n{USAGE}")),
    }
    .map_err(ApiError::into_message)?;
    serde_json::to_string(&park).map_err(|error| error.to_string())
}

/// `input` read as `T`, or why it can't be, naming the field at fault.
fn read<T: DeserializeOwned>(input: &str) -> Result<T, String> {
    serde_path_to_error::deserialize(&mut serde_json::Deserializer::from_str(input))
        .map_err(|error| error.to_string())
}
