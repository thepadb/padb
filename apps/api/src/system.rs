//! Saves as the system Contributor, for imports and seeding: only in-process, from `padb-api system`, never over HTTP. See ADR 0013 and ADR 0014

use serde::de::DeserializeOwned;
use sqlx::PgPool;

use crate::contributor::ContributorId;
use crate::error::ApiError;
use crate::parks::{self, NewPark, ParkId, Saved};

/// How to call `padb-api system`.
const USAGE: &str =
    "padb-api system create-park < parks.json\npadb-api system update-park <id> < update.json";

/// Runs the `padb-api system` command `args` with `input`, the JSON it reads, returning what it saved as JSON, or
/// what went wrong.
///
/// * `create-park` saves `input` as a new Park, as `POST /parks` takes it, returning the Park; or an array of them,
///   read whole and then saved in turn, returning an array. Each is its own save, so those before a refused one stay
///   saved.
/// * `update-park <id>` saves `input` to the Park `id`, as `PATCH /parks/{id}` takes it.
pub async fn run(db: &PgPool, args: &[String], input: &str) -> Result<String, String> {
    let saved = match args {
        [command] if command == "create-park" && input.trim_start().starts_with('[') => {
            let mut saved = Vec::new();
            for (index, park) in read::<Vec<NewPark>>(input)?.into_iter().enumerate() {
                saved.push(
                    create_park(db, park)
                        .await
                        .map_err(|error| format!("[{index}]: {error}"))?,
                );
            }
            serde_json::to_string(&saved)
        }
        [command] if command == "create-park" => {
            serde_json::to_string(&create_park(db, read(input)?).await?)
        }
        [command, id] if command == "update-park" => {
            let id: ParkId = id.parse().map_err(|_| format!("{id:?} is not a Park ID"))?;
            let park = parks::save_park_update(db, ContributorId::SYSTEM, id, read(input)?)
                .await
                .map_err(ApiError::into_message)?;
            serde_json::to_string(&park)
        }
        _ => return Err(format!("unknown command; use one of:\n{USAGE}")),
    };
    saved.map_err(|error| error.to_string())
}

/// Saves `park` as a new Park by the system Contributor, who has passed review, so it goes live.
async fn create_park(db: &PgPool, park: NewPark) -> Result<Saved, String> {
    parks::save_new_park(db, ContributorId::SYSTEM, park)
        .await
        .map_err(ApiError::into_message)
}

/// `input` read as `T`, or why it can't be, naming the field at fault.
fn read<T: DeserializeOwned>(input: &str) -> Result<T, String> {
    serde_path_to_error::deserialize(&mut serde_json::Deserializer::from_str(input))
        .map_err(|error| error.to_string())
}
