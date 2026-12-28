//! Public view structs and read queries for Rides. See ADR 0025.

use std::collections::{HashMap, HashSet};

use laravel::db::{self, col};
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::http::resources::manufacturer::{ManufacturerRefResource, manufacturer_names};
use crate::http::resources::{
    AreaResource, DEFAULT_LIMIT, NameHistoryEntryResource, StatusHistoryEntryResource,
};
use crate::models::ride::RideDetails;
use crate::models::{Area, Category, CoasterStats, Park, ParkStatus, Ride};

use super::ride_model::{RideModelRefResource, ride_model_names};

/// A Park as referenced from a Ride.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RideParkResource {
    /// UUIDv7 identifier.
    pub id: String,
    /// Current name of the Park.
    pub name: String,
}

/// A Ride as referenced by a Relocation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RideRefResource {
    /// UUIDv7 identifier.
    pub id: String,
    /// Current name of the Ride.
    pub name: String,
}

impl From<Ride> for RideRefResource {
    fn from(ride: Ride) -> Self {
        Self {
            id: ride.id.to_string(),
            name: ride.name,
        }
    }
}

#[derive(Default)]
pub(crate) struct RideRelocations {
    from: Option<RideRefResource>,
    to: Option<RideRefResource>,
}

// See ADR 0004.
pub(crate) async fn load_relocations(
    rides: &[Ride],
) -> laravel::Result<HashMap<Uuid, RideRelocations>> {
    if rides.is_empty() {
        return Ok(HashMap::new());
    }
    let source_ids: HashSet<_> = rides
        .iter()
        .filter_map(|ride| ride.relocated_from)
        .collect();
    let sources: HashMap<_, _> = Ride::query()
        .find_many(source_ids)
        .await?
        .into_iter()
        .map(|ride| (ride.id, RideRefResource::from(ride)))
        .collect();
    let ids: Vec<_> = rides.iter().map(|ride| ride.id).collect();
    let mut destinations: HashMap<_, _> = Ride::query()
        .filter(Ride::relocated_from.is_in(ids))
        .get()
        .await?
        .into_iter()
        .filter_map(|ride| Some((ride.relocated_from?, RideRefResource::from(ride))))
        .collect();
    Ok(rides
        .iter()
        .map(|ride| {
            let from = ride.relocated_from.and_then(|id| sources.get(&id).cloned());
            let to = destinations.remove(&ride.id);
            (ride.id, RideRelocations { from, to })
        })
        .collect())
}

/// A compact Ride summary for listing Rides on a Park sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RideSummaryResource {
    /// UUIDv7 identifier.
    pub id: String,
    /// Current name of the Ride.
    pub name: String,
    /// Category of the Ride.
    pub category: Category,
    /// Area identifier, or null if not tagged with an Area.
    pub area_id: Option<String>,
    /// Current Status, or null if unknown.
    pub status: Option<ParkStatus>,
}

/// Stats recorded only for Roller Coasters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CoasterStatsResource {
    /// Height in metres, or null if not recorded.
    pub height_m: Option<f64>,
    /// Drop in metres, or null if not recorded.
    pub drop_m: Option<f64>,
    /// Track length in metres, or null if not recorded.
    pub length_m: Option<f64>,
    /// Top speed in km/h, or null if not recorded.
    pub top_speed_kmh: Option<f64>,
    /// Number of inversions, or null if not recorded.
    pub inversions: Option<i32>,
    /// Whether the coaster is launched, or null if not recorded.
    pub launched: Option<bool>,
}

impl From<CoasterStats> for CoasterStatsResource {
    fn from(stats: CoasterStats) -> Self {
        Self {
            height_m: stats.height_m,
            drop_m: stats.drop_m,
            length_m: stats.length_m,
            top_speed_kmh: stats.top_speed_kmh,
            inversions: stats.inversions,
            launched: stats.launched,
        }
    }
}

/// A Ride as exposed by the public API and Inertia pages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RideResource {
    /// UUIDv7 identifier.
    pub id: String,
    /// Current name of the Ride.
    pub name: String,
    /// The Park this Ride belongs to.
    pub park: RideParkResource,
    /// Optional Area within the Park.
    pub area: Option<AreaResource>,
    /// The Manufacturer this Ride names, if known.
    pub manufacturer: Option<ManufacturerRefResource>,
    /// The Ride Model, or null if not recorded.
    pub ride_model: Option<RideModelRefResource>,
    /// The earlier Ride at its old Park, or null if not recorded.
    pub relocated_from: Option<RideRefResource>,
    /// The new Ride at its new Park, or null if no Ride names this one as its source.
    pub relocated_to: Option<RideRefResource>,
    /// Broad Category of the Ride.
    pub category: Category,
    /// Minimum rider height in centimetres, or null if none or unknown.
    pub min_height_cm: Option<i32>,
    /// Maximum rider height in centimetres, or null if none or unknown.
    pub max_height_cm: Option<i32>,
    /// Coaster stats, present only for Roller Coasters.
    // See ADR 0005.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coaster: Option<CoasterStatsResource>,
    /// Status History in saved order.
    pub status_history: Vec<StatusHistoryEntryResource>,
    /// Name History in saved order; the last entry is the current name.
    pub name_history: Vec<NameHistoryEntryResource>,
}

/// One page of Rides from `/api/v1/rides`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RidePageResource {
    /// Rides on this page, oldest first.
    pub rides: Vec<RideResource>,
    /// Cursor to pass as `after` for the next page, or null when the list ends.
    pub next: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct BrowseRide {
    id: String,
    name: String,
}

#[derive(Serialize, JsonSchema)]
pub struct BrowseRidePage {
    rides: Vec<BrowseRide>,
    next: Option<String>,
}

pub async fn browse_rides(park: Uuid, after: Option<Uuid>) -> laravel::Result<BrowseRidePage> {
    let mut query = db::table("rides")
        .select(["id", "name"])
        .filter(col("park_id").eq(park));
    if let Some(after) = after {
        query = query.filter(col("id").gt(after));
    }
    let mut rows: Vec<(Uuid, String)> = query.order_by("id").limit(DEFAULT_LIMIT + 1).get().await?;
    let has_more = rows.len() > DEFAULT_LIMIT as usize;
    rows.truncate(DEFAULT_LIMIT as usize);
    let next = rows
        .last()
        .filter(|_| has_more)
        .map(|(id, _)| id.to_string());
    let rides = rows
        .into_iter()
        .map(|(id, name)| BrowseRide {
            id: id.to_string(),
            name,
        })
        .collect();
    Ok(BrowseRidePage { rides, next })
}

impl RideResource {
    pub(crate) fn from_ride(
        ride: &Ride,
        park_name: &str,
        area_name: Option<&str>,
        manufacturer_name: Option<&str>,
        ride_model_name: Option<&str>,
        details: &RideDetails,
        relocations: &RideRelocations,
    ) -> Self {
        Self {
            id: ride.id.to_string(),
            name: ride.name.clone(),
            park: RideParkResource {
                id: ride.park_id.to_string(),
                name: park_name.to_owned(),
            },
            area: ride.area_id.zip(area_name).map(|(id, name)| AreaResource {
                id: id.to_string(),
                name: name.to_owned(),
            }),
            manufacturer: ride
                .manufacturer_id
                .zip(manufacturer_name)
                .map(|(id, name)| ManufacturerRefResource {
                    id: id.to_string(),
                    name: name.to_owned(),
                }),
            ride_model: ride.ride_model_id.zip(ride_model_name).map(|(id, name)| {
                RideModelRefResource {
                    id: id.to_string(),
                    name: name.to_owned(),
                }
            }),
            relocated_from: relocations.from.clone(),
            relocated_to: relocations.to.clone(),
            category: ride.category,
            min_height_cm: ride.min_height_cm,
            max_height_cm: ride.max_height_cm,
            coaster: (ride.category == Category::Coaster).then(|| details.coaster.into()),
            status_history: details
                .statuses
                .iter()
                .map(|entry| StatusHistoryEntryResource {
                    status: entry.status,
                    began: entry.began,
                })
                .collect(),
            name_history: details
                .names
                .iter()
                .map(|entry| NameHistoryEntryResource {
                    name: entry.name.clone(),
                    first_used: entry.first_used,
                })
                .collect(),
        }
    }
}

pub async fn current_ride(id: Uuid) -> laravel::Result<Option<(RideResource, i64)>> {
    let Some(ride) = Ride::find(id).await? else {
        return Ok(None);
    };
    let version = ride.version;
    let mut resources = load_ride_resources(vec![ride]).await?;
    let Some(resource) = resources.pop() else {
        return Ok(None);
    };
    Ok(Some((resource, version)))
}

pub async fn load_ride_resources(rides: Vec<Ride>) -> laravel::Result<Vec<RideResource>> {
    if rides.is_empty() {
        return Ok(Vec::new());
    }
    let ride_ids: Vec<_> = rides.iter().map(|ride| ride.id).collect();
    let park_ids: HashSet<_> = rides.iter().map(|ride| ride.park_id).collect();
    let area_ids: HashSet<_> = rides.iter().filter_map(|ride| ride.area_id).collect();
    let manufacturers = manufacturer_names(
        rides
            .iter()
            .filter_map(|ride| ride.manufacturer_id)
            .collect(),
    )
    .await?;
    let ride_models =
        ride_model_names(rides.iter().filter_map(|ride| ride.ride_model_id).collect()).await?;
    let details = RideDetails::load(ride_ids).await?;
    let relocations = load_relocations(&rides).await?;
    let parks: HashMap<_, _> = Park::query()
        .find_many(park_ids)
        .await?
        .into_iter()
        .map(|park| (park.id, park.name))
        .collect();
    let areas: HashMap<_, _> = Area::query()
        .find_many(area_ids)
        .await?
        .into_iter()
        .map(|area| (area.id, area.name))
        .collect();
    let empty = RideDetails::default();
    let no_relocation = RideRelocations::default();
    Ok(rides
        .iter()
        .filter_map(|ride| {
            let park_name = parks.get(&ride.park_id)?;
            let area_name = ride
                .area_id
                .and_then(|area_id| areas.get(&area_id).map(String::as_str));
            let ride_details = details.get(&ride.id).unwrap_or(&empty);
            Some(RideResource::from_ride(
                ride,
                park_name,
                area_name,
                ride.manufacturer_id
                    .and_then(|id| manufacturers.get(&id).map(String::as_str)),
                ride.ride_model_id
                    .and_then(|id| ride_models.get(&id).map(String::as_str)),
                ride_details,
                relocations.get(&ride.id).unwrap_or(&no_relocation),
            ))
        })
        .collect())
}

pub async fn list_rides(
    after: Option<Uuid>,
    limit: u64,
    park: Option<Uuid>,
    category: Option<Category>,
    manufacturer: Option<Uuid>,
    ride_model: Option<Uuid>,
) -> laravel::Result<RidePageResource> {
    let mut query = Ride::query().order_by(Ride::id);
    if let Some(after) = after {
        query = query.filter(Ride::id.gt(after));
    }
    if let Some(park) = park {
        query = query.filter(Ride::park_id.eq(park));
    }
    if let Some(category) = category {
        query = query.filter(Ride::category.eq(category));
    }
    if let Some(manufacturer) = manufacturer {
        query = query.filter(Ride::manufacturer_id.eq(manufacturer));
    }
    if let Some(ride_model) = ride_model {
        query = query.filter(Ride::ride_model_id.eq(ride_model));
    }
    let mut rows = query.limit(limit + 1).get().await?;
    let has_more = rows.len() as u64 > limit;
    rows.truncate(limit as usize);
    let next = if has_more {
        rows.last().map(|record| record.id.to_string())
    } else {
        None
    };
    let rides = load_ride_resources(rows).await?;
    Ok(RidePageResource { rides, next })
}

pub async fn list_park_rides(park_id: Uuid) -> laravel::Result<Vec<RideSummaryResource>> {
    let rows = Ride::query()
        .filter(Ride::park_id.eq(park_id))
        .order_by(Ride::name)
        .order_by(Ride::id)
        .get()
        .await?;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let details = RideDetails::load(rows.iter().map(|ride| ride.id).collect()).await?;
    Ok(rows
        .into_iter()
        .map(|ride| {
            let status = details
                .get(&ride.id)
                .and_then(|entry| entry.statuses.last())
                .map(|entry| entry.status);
            RideSummaryResource {
                id: ride.id.to_string(),
                name: ride.name,
                category: ride.category,
                area_id: ride.area_id.map(|id| id.to_string()),
                status,
            }
        })
        .collect())
}

pub async fn list_manufacturer_rides(manufacturer_id: Uuid) -> laravel::Result<Vec<BrowseRide>> {
    list_related_rides(Ride::manufacturer_id.eq(manufacturer_id)).await
}

pub async fn list_ride_model_rides(ride_model_id: Uuid) -> laravel::Result<Vec<BrowseRide>> {
    list_related_rides(Ride::ride_model_id.eq(ride_model_id)).await
}

async fn list_related_rides(filter: laravel::db::Condition) -> laravel::Result<Vec<BrowseRide>> {
    Ok(Ride::query()
        .filter(filter)
        .order_by(Ride::name)
        .order_by(Ride::id)
        .get()
        .await?
        .into_iter()
        .map(|ride| BrowseRide {
            id: ride.id.to_string(),
            name: ride.name,
        })
        .collect())
}
