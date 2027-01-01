use laravel::db::seeder;
use laravel::str::Uuid;
use serde::Deserialize;

use crate::models::placed::Owner;
use crate::models::{
    Category, Country, MeetAndGreet, MeetAndGreetNameHistory, MeetAndGreetSave, NameHistoryEntry,
    NewRide, Park, ParkNameHistory, ParkSave, ParkSaveResult, Placement, Ride, RideNameHistory,
    RideSave, SaveResult, Show, ShowNameHistory, ShowSave, WalkThrough, WalkThroughNameHistory,
    WalkThroughSave,
};

#[derive(Deserialize)]
struct SeedPark {
    name: String,
    country: Country,
    attractions: Vec<SeedAttraction>,
}

#[derive(Deserialize)]
struct SeedAttraction {
    name: String,
    #[serde(flatten)]
    kind: SeedKind,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum SeedKind {
    Ride {
        category: Category,
        min_height_cm: Option<i32>,
        max_height_cm: Option<i32>,
    },
    Show,
    MeetAndGreet,
    WalkThrough,
}

macro_rules! matching_record {
    ($Record:ident, $Names:ident, $owner:ident, $scope:expr, $name:expr) => {{
        let current = $Record::query()
            .filter($scope)
            .filter($Record::name.eq($name))
            .first()
            .await?;
        if let Some(record) = current {
            Some(record.id)
        } else {
            let ids: Vec<_> = $Names::query()
                .filter($Names::name.eq($name))
                .get()
                .await?
                .into_iter()
                .map(|entry| entry.$owner)
                .collect();
            if ids.is_empty() {
                None
            } else {
                let matches = $Record::query()
                    .filter($scope)
                    .filter($Record::id.is_in(ids))
                    .get()
                    .await?;
                match matches.as_slice() {
                    [] => None,
                    [record] => Some(record.id),
                    _ => {
                        return Err(laravel::Error::msg(format!(
                            "Multiple {} records have {:?} in Name History",
                            stringify!($Record),
                            $name
                        )));
                    }
                }
            }
        }
    }};
}

macro_rules! seed_attraction {
    ($Record:ident, $Names:ident, $owner:ident, $Save:ident, $park_id:expr, $name:expr, $fields:expr) => {{
        if matching_record!(
            $Record,
            $Names,
            $owner,
            $Record::park_id.eq($park_id),
            $name.as_str()
        )
        .is_none()
        {
            let result =
                $Record::save_as_system(None, $Save::Create(placement($park_id, &$name), $fields))
                    .await?;
            if !matches!(result, SaveResult::Saved(_)) {
                return Err(laravel::Error::msg(format!(
                    "Could not seed {} {:?}",
                    stringify!($Record),
                    $name
                )));
            }
        }
    }};
}

fn placement(park_id: Uuid, name: &str) -> Placement {
    Placement {
        owner: Owner::park(park_id),
        area_id: None,
        names: vec![NameHistoryEntry {
            name: name.to_owned(),
            first_used: None,
        }],
        statuses: Vec::new(),
    }
}

/// Seed Parks and their Attractions from the Parks' own websites, skipping any that already exist.
/// See ADR 0002: each Park in the JSON lists the pages its facts came from (`sources`), and the terms
/// that were read and when (`terms`, `terms_read_on`).
#[seeder(without_events)]
pub async fn official_parks() -> laravel::Result<()> {
    let parks: Vec<SeedPark> = serde_json::from_str(include_str!("official_parks.json"))?;

    // See ADR 0014 and ADR 0018.
    for seed in parks {
        let park_id = find_or_create_park(seed.name, seed.country).await?;
        for SeedAttraction { name, kind } in seed.attractions {
            match kind {
                SeedKind::Ride {
                    category,
                    min_height_cm,
                    max_height_cm,
                } => seed_attraction!(
                    Ride,
                    RideNameHistory,
                    ride_id,
                    RideSave,
                    park_id,
                    name,
                    NewRide {
                        category,
                        min_height_cm,
                        max_height_cm,
                        manufacturer_id: None,
                        ride_model_id: None,
                        relocated_from: None,
                        coaster: None,
                    }
                ),
                SeedKind::Show => {
                    seed_attraction!(Show, ShowNameHistory, show_id, ShowSave, park_id, name, ())
                }
                SeedKind::MeetAndGreet => seed_attraction!(
                    MeetAndGreet,
                    MeetAndGreetNameHistory,
                    meet_and_greet_id,
                    MeetAndGreetSave,
                    park_id,
                    name,
                    ()
                ),
                SeedKind::WalkThrough => seed_attraction!(
                    WalkThrough,
                    WalkThroughNameHistory,
                    walk_through_id,
                    WalkThroughSave,
                    park_id,
                    name,
                    ()
                ),
            }
        }
    }

    Ok(())
}

/// Parks in different countries can share a name (e.g. Disneyland Park), so both must match.
async fn find_or_create_park(name: String, country: Country) -> laravel::Result<Uuid> {
    if let Some(id) = matching_record!(
        Park,
        ParkNameHistory,
        park_id,
        Park::country.eq(country.as_str()),
        name.as_str()
    ) {
        return Ok(id);
    }
    let label = format!("Park {name:?} ({country})");
    match Park::save_as_system(None, ParkSave::Create { name, country }).await? {
        ParkSaveResult::Saved(park) => Ok(park.id),
        ParkSaveResult::Invalid(error) => Err(laravel::Error::msg(format!(
            "Could not seed {label}: {error}"
        ))),
        _ => Err(laravel::Error::msg(format!("Could not seed {label}"))),
    }
}
