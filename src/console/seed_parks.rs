use std::io::Read;

use laravel::console::{Console, command};
use laravel::db;
use laravel::model::create;
use serde::Deserialize;

use crate::http::resources::load_park_resources;
use crate::models::{
    Area, Country, Park, ParkNameHistory, ParkStatus, ParkStatusHistory, PartialDate, RecordType,
};

#[derive(Deserialize)]
struct SeedStatus {
    status: ParkStatus,
    began: Option<PartialDate>,
}

#[derive(Deserialize)]
struct SeedName {
    name: String,
    first_used: Option<PartialDate>,
}

#[derive(Deserialize)]
struct SeedArea {
    name: String,
}

#[derive(Deserialize)]
struct SeedParkInput {
    country: Country,
    #[serde(default)]
    status_history: Vec<SeedStatus>,
    name_history: Vec<SeedName>,
    #[serde(default)]
    areas: Vec<SeedArea>,
}

/// Inserts Parks from JSON on stdin and prints the saved ParkResources as JSON.
#[command("seed:parks")]
async fn seed_parks(_console: &mut Console) -> laravel::Result<()> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    let specs: Vec<SeedParkInput> =
        serde_json::from_str(&input).map_err(|error| laravel::Error::msg(error.to_string()))?;

    let created = db::transaction(async move |_| {
        let mut parks = Vec::with_capacity(specs.len());
        for spec in specs {
            let current_name = spec
                .name_history
                .last()
                .ok_or_else(|| laravel::Error::msg("name_history must not be empty"))?
                .name
                .clone();

            let park = create!(Park {
                name: current_name,
                country: spec.country.as_str().to_owned(),
            })
            .await?;

            for (position, entry) in spec.status_history.into_iter().enumerate() {
                let (began_date, began_precision) = entry.began.map(PartialDate::to_stored).unzip();
                create!(ParkStatusHistory {
                    park_id: park.id,
                    position: position as i32,
                    status: entry.status,
                    began_date,
                    began_precision,
                })
                .await?;
            }

            for (position, entry) in spec.name_history.into_iter().enumerate() {
                let (first_used_date, first_used_precision) =
                    entry.first_used.map(PartialDate::to_stored).unzip();
                create!(ParkNameHistory {
                    park_id: park.id,
                    position: position as i32,
                    name: entry.name,
                    first_used_date,
                    first_used_precision,
                })
                .await?;
            }

            for area in spec.areas {
                create!(Area {
                    park_id: park.id,
                    name: area.name,
                })
                .await?;
            }

            RecordType::Park.record_change(park.id).await?;
            parks.push(park);
        }
        load_park_resources(parks).await
    })
    .await?;

    let json =
        serde_json::to_string(&created).map_err(|error| laravel::Error::msg(error.to_string()))?;
    println!("{json}");
    Ok(())
}
