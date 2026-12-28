use std::io::Read;

use laravel::console::command;
use laravel::str::Uuid;
use serde::Deserialize;

use crate::http::resources::load_park_resources;
use crate::models::review::{MAX_REASON_LENGTH, delete_record};
use crate::models::{
    AreaSave, Country, InvalidParkSave, NameHistoryEntry, OperatorHistorySave, Park, ParkFields,
    ParkSave, ParkSaveResult, RecordType, StatusHistoryEntry,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreatePark {
    country: Country,
    name_history: Vec<NameHistoryEntry>,
    #[serde(default)]
    status_history: Vec<StatusHistoryEntry>,
    #[serde(default)]
    areas: Vec<AreaSave>,
    #[serde(default)]
    operator_history: Vec<OperatorHistorySave>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct UpdatePark {
    #[serde(deserialize_with = "present")]
    country: Option<Country>,
    #[serde(deserialize_with = "present")]
    name_history: Option<Vec<NameHistoryEntry>>,
    #[serde(deserialize_with = "present")]
    status_history: Option<Vec<StatusHistoryEntry>>,
    #[serde(deserialize_with = "present")]
    areas: Option<Vec<AreaSave>>,
    #[serde(deserialize_with = "present")]
    operator_history: Option<Vec<OperatorHistorySave>>,
}

/// Delete a Park as an Admin, erasing the contents of its Revisions.
#[command("delete-park")]
async fn delete_park(
    id: String,
    #[arg(long = "as")] username: String,
    #[arg(long)] reason: Option<String>,
) -> laravel::Result<()> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| laravel::Error::msg(format!("{id:?} is not a Park ID")))?;
    let reason = reason
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    if reason
        .as_ref()
        .is_some_and(|reason| reason.chars().count() > MAX_REASON_LENGTH)
    {
        return Err(laravel::Error::msg(
            "Use at most 500 characters for the reason",
        ));
    }
    delete_record(RecordType::Park, id, &username, reason).await?;
    println!("Park {id} is Deleted");
    Ok(())
}

fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    input: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(input).map(Some)
}

fn read_input() -> laravel::Result<String> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    Ok(input)
}

fn decode<T: serde::de::DeserializeOwned>(input: &str) -> laravel::Result<T> {
    let mut decoder = serde_json::Deserializer::from_str(input);
    let value = serde_path_to_error::deserialize(&mut decoder)
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    decoder
        .end()
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    Ok(value)
}

async fn save(id: Option<Uuid>, fields: ParkFields) -> laravel::Result<Park> {
    match Park::save_as_system(id, ParkSave::Fields(fields)).await? {
        ParkSaveResult::Saved(park) => Ok(park),
        ParkSaveResult::NotFound => Err(laravel::Error::msg("Park not found")),
        ParkSaveResult::Unchanged => Err(laravel::Error::msg("This save changes nothing")),
        ParkSaveResult::Invalid(InvalidParkSave::EmptyNameHistory) => {
            Err(laravel::Error::msg("name_history must not be empty"))
        }
        ParkSaveResult::Invalid(error) => Err(laravel::Error::msg(error.to_string())),
        _ => Err(laravel::Error::msg("The Park could not be saved")),
    }
}

/// Create one or more Parks from JSON on stdin as the system Contributor.
#[command("create-park")]
async fn create_park() -> laravel::Result<()> {
    let input = read_input()?;
    let many = input.trim_start().starts_with('[');
    let specs = if many {
        decode::<Vec<CreatePark>>(&input)?
    } else {
        vec![decode(&input)?]
    };
    let mut saved = Vec::with_capacity(specs.len());
    for (index, spec) in specs.into_iter().enumerate() {
        let result = save(
            None,
            ParkFields {
                country: Some(spec.country),
                names: Some(spec.name_history),
                statuses: Some(spec.status_history),
                areas: Some(spec.areas),
                operators: Some(spec.operator_history),
            },
        )
        .await;
        saved.push(result.map_err(|error| indexed_error(many, index, error))?);
    }
    print_saved(saved, many).await
}

fn indexed_error(many: bool, index: usize, error: impl std::fmt::Display) -> laravel::Error {
    laravel::Error::msg(if many {
        format!("[{index}]: {error}")
    } else {
        error.to_string()
    })
}

/// Update a Park's fields from JSON on stdin as the system Contributor.
#[command("update-park")]
async fn update_park(id: String) -> laravel::Result<()> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| laravel::Error::msg(format!("{id:?} is not a Park ID")))?;
    let spec: UpdatePark = decode(&read_input()?)?;
    let saved = save(
        Some(id),
        ParkFields {
            country: spec.country,
            names: spec.name_history,
            statuses: spec.status_history,
            areas: spec.areas,
            operators: spec.operator_history,
        },
    )
    .await?;
    print_saved(vec![saved], false).await
}

async fn print_saved(parks: Vec<Park>, many: bool) -> laravel::Result<()> {
    let resources = load_park_resources(parks).await?;
    let json = if many {
        serde_json::to_string(&resources)
    } else {
        serde_json::to_string(&resources[0])
    }
    .map_err(|error| laravel::Error::msg(error.to_string()))?;
    println!("{json}");
    Ok(())
}
