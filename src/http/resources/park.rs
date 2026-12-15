//! Public view structs and read queries for Parks. See ADR 0025.

use std::collections::HashMap;

use laravel::db;
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::models::{
    Area, Country, Park, ParkNameHistory, ParkStatus, ParkStatusHistory, PartialDate,
};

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

/// One entry in a Park's Status History.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StatusHistoryEntryResource {
    /// The Park's Status during this period.
    pub status: ParkStatus,
    /// When this Status began, as a Partial Date (`YYYY`, `YYYY-MM` or `YYYY-MM-DD`), or null if unknown.
    pub began: Option<PartialDate>,
}

/// One entry in a Park's Name History. See ADR 0018.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NameHistoryEntryResource {
    /// The name the Park used.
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
    /// Officially assigned ISO 3166-1 alpha-2 country code.
    pub country: String,
    /// Optional Resort identifier. Always null until Resorts exist.
    pub resort: Option<String>,
    /// Status History in saved order.
    pub status_history: Vec<StatusHistoryEntryResource>,
    /// Name History in saved order; the last entry is the current name.
    pub name_history: Vec<NameHistoryEntryResource>,
    /// Areas belonging to the Park, by name.
    pub areas: Vec<AreaResource>,
}

/// One page of Parks from `/api/v1/parks`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ParkPageResource {
    /// Parks on this page, oldest first.
    pub parks: Vec<ParkResource>,
    /// Cursor to pass as `after` for the next page, or null when there are no more Parks.
    pub next: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct BrowsePark {
    id: String,
    name: String,
}

#[derive(Serialize, JsonSchema)]
pub struct BrowseParkPage {
    parks: Vec<BrowsePark>,
    next: Option<String>,
}

pub async fn browse_parks() -> laravel::Result<BrowseParkPage> {
    let mut rows: Vec<(Uuid, String)> = db::table("parks")
        .select(["id", "name"])
        .order_by("id")
        .limit(DEFAULT_LIMIT + 1)
        .get()
        .await?;
    let has_more = rows.len() > DEFAULT_LIMIT as usize;
    rows.truncate(DEFAULT_LIMIT as usize);
    let parks: Vec<_> = rows
        .into_iter()
        .map(|(id, name)| BrowsePark {
            id: id.to_string(),
            name,
        })
        .collect();
    let next = parks
        .last()
        .filter(|_| has_more)
        .map(|park| park.id.clone());
    Ok(BrowseParkPage { parks, next })
}

/// Loads a single Park with its Areas, Status History and Name History.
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

/// Batch-loads Areas, Status History and Name History for `parks` in 3 queries.
pub async fn load_park_resources(parks: Vec<Park>) -> laravel::Result<Vec<ParkResource>> {
    if parks.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<Uuid> = parks.iter().map(|park| park.id).collect();

    let areas = Area::query()
        .filter(Area::park_id.is_in(ids.clone()))
        .order_by(Area::name)
        .order_by(Area::id)
        .get()
        .await?;
    let statuses = ParkStatusHistory::query()
        .filter(ParkStatusHistory::park_id.is_in(ids.clone()))
        .order_by(ParkStatusHistory::position)
        .get()
        .await?;
    let names = ParkNameHistory::query()
        .filter(ParkNameHistory::park_id.is_in(ids))
        .order_by(ParkNameHistory::position)
        .get()
        .await?;

    let mut areas_by_park: HashMap<Uuid, Vec<AreaResource>> = HashMap::new();
    for area in areas {
        areas_by_park
            .entry(area.park_id)
            .or_default()
            .push(AreaResource {
                id: area.id.to_string(),
                name: area.name,
            });
    }

    let mut statuses_by_park: HashMap<Uuid, Vec<StatusHistoryEntryResource>> = HashMap::new();
    for entry in statuses {
        statuses_by_park
            .entry(entry.park_id)
            .or_default()
            .push(StatusHistoryEntryResource {
                status: entry.status,
                began: PartialDate::read_stored(entry.began_date, entry.began_precision),
            });
    }

    let mut names_by_park: HashMap<Uuid, Vec<NameHistoryEntryResource>> = HashMap::new();
    for entry in names {
        names_by_park
            .entry(entry.park_id)
            .or_default()
            .push(NameHistoryEntryResource {
                name: entry.name,
                first_used: PartialDate::read_stored(
                    entry.first_used_date,
                    entry.first_used_precision,
                ),
            });
    }

    Ok(parks
        .into_iter()
        .map(|park| {
            let id = park.id;
            ParkResource {
                id: id.to_string(),
                name: park.name,
                country: park.country,
                resort: None,
                status_history: statuses_by_park.remove(&id).unwrap_or_default(),
                name_history: names_by_park.remove(&id).unwrap_or_default(),
                areas: areas_by_park.remove(&id).unwrap_or_default(),
            }
        })
        .collect())
}
