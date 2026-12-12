use std::io::Read;

use laravel::console::command;
use laravel::str::Uuid;
use serde::Deserialize;

use crate::http::resources::load_park_resources;
use crate::models::{Country, NameHistoryEntry, Park, ParkSave, ParkSaveResult};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreatePark {
    country: Country,
    name_history: Vec<NameHistoryEntry>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct UpdatePark {
    #[serde(deserialize_with = "present")]
    country: Option<Country>,
    #[serde(deserialize_with = "present")]
    name_history: Option<Vec<NameHistoryEntry>>,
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

fn validate_names(names: Vec<NameHistoryEntry>) -> laravel::Result<Vec<NameHistoryEntry>> {
    if names.is_empty() {
        return Err(laravel::Error::msg("name_history must not be empty"));
    }
    for (index, entry) in names.iter().enumerate() {
        if entry.name.trim().is_empty() {
            return Err(laravel::Error::msg(format!(
                "name_history[{index}].name must not be blank"
            )));
        }
    }
    Ok(names)
}

async fn save(
    id: Option<Uuid>,
    names: Option<Vec<NameHistoryEntry>>,
    country: Option<Country>,
) -> laravel::Result<Park> {
    let names = names.map(validate_names).transpose()?;
    match Park::save_as_system(id, ParkSave::Import { names, country }).await? {
        ParkSaveResult::Saved(park) => Ok(park),
        ParkSaveResult::NotFound => Err(laravel::Error::msg("Park not found")),
        ParkSaveResult::Unchanged => Err(laravel::Error::msg("This save changes nothing")),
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
        let result = save(None, Some(spec.name_history), Some(spec.country)).await;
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

/// Update a Park's Name History or Country from JSON on stdin as the system Contributor.
#[command("update-park")]
async fn update_park(id: String) -> laravel::Result<()> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| laravel::Error::msg(format!("{id:?} is not a Park ID")))?;
    let spec: UpdatePark = decode(&read_input()?)?;
    let saved = save(Some(id), spec.name_history, spec.country).await?;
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
