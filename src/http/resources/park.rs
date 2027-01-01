//! Public view structs and read queries for Parks. See ADR 0025.

use std::collections::HashSet;

use laravel::db::{self, col};
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::http::resources::operator::OperatorRefResource;
use crate::http::resources::resort::ResortRefResource;
use crate::models::{Country, OperatorHistoryEntry, Park, ParkDetails, ParkStatus, PartialDate};

pub const DEFAULT_LIMIT: u64 = 50;
pub const MAX_LIMIT: u64 = 100;

/// An error message returned by `/api/v1`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ErrorBody {
    /// Human-readable error message.
    pub error: String,
}

/// An Area belonging to a Park.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AreaResource {
    /// UUIDv7 identifier.
    pub id: String,
    /// Display name of the Area.
    pub name: String,
}

/// One entry in a record's Status History.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StatusHistoryEntryResource {
    /// The record's Status during this period.
    pub status: ParkStatus,
    /// When this Status began, as a Partial Date (`YYYY`, `YYYY-MM` or `YYYY-MM-DD`), or null if unknown.
    pub began: Option<PartialDate>,
}

/// One entry in a Park's or Resort's Operator History.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OperatorHistoryEntryResource {
    /// The Operator during this period.
    pub operator: OperatorRefResource,
    /// When this Operator took over, as a Partial Date (`YYYY`, `YYYY-MM` or `YYYY-MM-DD`), or null if unknown.
    pub took_over: Option<PartialDate>,
}

impl From<&OperatorHistoryEntry> for OperatorHistoryEntryResource {
    fn from(entry: &OperatorHistoryEntry) -> Self {
        Self {
            operator: OperatorRefResource {
                id: entry.operator.id.to_string(),
                name: entry.operator.name.clone(),
            },
            took_over: entry.took_over,
        }
    }
}

/// One entry in a record's Name History. See ADR 0018.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NameHistoryEntryResource {
    /// The name the record used.
    pub name: String,
    /// When this name was first used, as a Partial Date (`YYYY`, `YYYY-MM` or `YYYY-MM-DD`), or null if unknown.
    pub first_used: Option<PartialDate>,
}

/// A Park as exposed by the public API and Inertia pages. See ADR 0025.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ParkResource {
    /// UUIDv7 identifier.
    pub id: String,
    /// Current name of the Park.
    pub name: String,
    /// Country code: ISO 3166-1 alpha-2, or ISO 3166-2 for the countries of the UK (`GB-ENG`, `GB-NIR`, `GB-SCT`, `GB-WLS`).
    pub country: String,
    /// The Resort this Park belongs to, or null for a standalone Park.
    pub resort: Option<ResortRefResource>,
    /// Status History in saved order.
    pub status_history: Vec<StatusHistoryEntryResource>,
    /// Name History in saved order; the last entry is the current name.
    pub name_history: Vec<NameHistoryEntryResource>,
    /// Areas belonging to the Park, by name.
    pub areas: Vec<AreaResource>,
    /// Operator History in saved order; the last entry is the current Operator.
    pub operator_history: Vec<OperatorHistoryEntryResource>,
}

/// One page of Parks from `/api/v1/parks`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ParkPageResource {
    /// Parks on this page, oldest first.
    pub parks: Vec<ParkResource>,
    /// Cursor to pass as `after` for the next page, or null when there are no more Parks.
    pub next: Option<String>,
}

#[derive(Clone, Serialize, JsonSchema)]
pub struct BrowsePark {
    pub(super) id: String,
    name: String,
    country: String,
    has_rides: bool,
    has_shows: bool,
    has_meet_and_greets: bool,
    has_walk_throughs: bool,
    has_restaurants: bool,
    has_shops: bool,
    has_events: bool,
}

#[derive(Serialize, JsonSchema)]
pub struct BrowseParkPage {
    pub(super) parks: Vec<BrowsePark>,
    next: Option<String>,
}

pub async fn browse_resort_parks(
    resort: Uuid,
    after: Option<Uuid>,
) -> laravel::Result<BrowseParkPage> {
    let mut query = Park::query().filter(Park::resort_id.eq(resort));
    if let Some(after) = after {
        query = query.filter(Park::id.gt(after));
    }
    let mut rows = query
        .order_by(Park::id)
        .limit(DEFAULT_LIMIT + 1)
        .get()
        .await?;
    let has_more = rows.len() > DEFAULT_LIMIT as usize;
    rows.truncate(DEFAULT_LIMIT as usize);
    let parks = load_browse_parks(rows).await?;
    let next = parks
        .last()
        .filter(|_| has_more)
        .map(|park| park.id.clone());
    Ok(BrowseParkPage { parks, next })
}

pub(super) async fn load_browse_parks(rows: Vec<Park>) -> laravel::Result<Vec<BrowsePark>> {
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let park_ids: Vec<_> = rows.iter().map(|park| park.id).collect();
    let with_rides = parks_with("rides", &park_ids).await?;
    let with_shows = parks_with("shows", &park_ids).await?;
    let with_meet_and_greets = parks_with("meet_and_greets", &park_ids).await?;
    let with_walk_throughs = parks_with("walk_throughs", &park_ids).await?;
    let with_restaurants = parks_with("restaurants", &park_ids).await?;
    let with_shops = parks_with("shops", &park_ids).await?;
    let with_events = parks_with("events", &park_ids).await?;
    Ok(rows
        .into_iter()
        .map(
            |Park {
                 id, name, country, ..
             }| BrowsePark {
                id: id.to_string(),
                name,
                country,
                has_rides: with_rides.contains(&id),
                has_shows: with_shows.contains(&id),
                has_meet_and_greets: with_meet_and_greets.contains(&id),
                has_walk_throughs: with_walk_throughs.contains(&id),
                has_restaurants: with_restaurants.contains(&id),
                has_shops: with_shops.contains(&id),
                has_events: with_events.contains(&id),
            },
        )
        .collect())
}

async fn parks_with(table: &str, park_ids: &[Uuid]) -> laravel::Result<HashSet<Uuid>> {
    let ids: Vec<Uuid> = db::table(table)
        .filter(col("park_id").is_in(park_ids.to_vec()))
        .select(["park_id"])
        .distinct()
        .pluck("park_id")
        .await?;
    Ok(ids.into_iter().collect())
}

/// Loads a single Park with its Areas, Status History, Name History and Operator History.
pub async fn find_park(id: Uuid) -> laravel::Result<Option<ParkResource>> {
    let Some(park) = Park::query().filter(Park::id.eq(id)).first().await? else {
        return Ok(None);
    };
    load_current_park_resource(park).await
}

pub async fn load_current_park_resource(park: Park) -> laravel::Result<Option<ParkResource>> {
    let id = park.id;
    let resource = load_park_resources(vec![park])
        .await?
        .pop()
        .expect("one Park");
    if resource.name_history.is_empty() && !Park::query().filter(Park::id.eq(id)).exists().await? {
        return Ok(None);
    }
    Ok(Some(resource))
}

/// Lists one cursor-paged slice of Parks, oldest first, optionally filtered by Country.
pub async fn list_parks(
    after: Option<Uuid>,
    limit: u64,
    country: Option<&Country>,
) -> laravel::Result<ParkPageResource> {
    let mut query = Park::query().order_by(Park::id);
    if let Some(country) = country {
        query = query.filter(Park::country.eq(country.as_str()));
    }
    if let Some(after) = after {
        query = query.filter(Park::id.gt(after));
    }
    let mut rows = query.limit(limit + 1).get().await?;
    let has_more = rows.len() as u64 > limit;
    if has_more {
        rows.truncate(limit as usize);
    }
    let next = if has_more {
        rows.last().map(|park| park.id.to_string())
    } else {
        None
    };
    let parks = load_park_resources(rows).await?;
    Ok(ParkPageResource { parks, next })
}

/// Batch-loads Areas, histories and Resorts for `parks`.
pub async fn load_park_resources(parks: Vec<Park>) -> laravel::Result<Vec<ParkResource>> {
    let mut details = ParkDetails::for_parks(&parks).await?;
    Ok(parks
        .into_iter()
        .map(|park| {
            let details = details.remove(&park.id).unwrap_or_default();
            ParkResource::from_park(&park, &details)
        })
        .collect())
}

impl ParkResource {
    pub(crate) fn from_park(park: &Park, details: &ParkDetails) -> Self {
        Self {
            id: park.id.to_string(),
            name: park.name.clone(),
            country: park.country.clone(),
            resort: details.resort.clone(),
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
            operator_history: details.operators.iter().map(Into::into).collect(),
            areas: details
                .areas
                .iter()
                .map(|area| AreaResource {
                    id: area.id.to_string(),
                    name: area.name.clone(),
                })
                .collect(),
        }
    }
}
