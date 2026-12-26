//! Public view structs and read queries for Ride Models. See ADR 0025.

use std::collections::{HashMap, HashSet};

use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::http::resources::NameHistoryEntryResource;
use crate::http::resources::manufacturer::{ManufacturerRefResource, manufacturer_names};
use crate::models::ride_model::load_names;
use crate::models::{Category, CoasterStats, NameHistoryEntry, RideModel, RideModelCoaster};

use super::ride::CoasterStatsResource;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RideModelRefResource {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RideModelOption {
    pub id: String,
    pub name: String,
    pub manufacturer: ManufacturerRefResource,
    pub category: Option<Category>,
    pub min_height_cm: Option<i32>,
    pub max_height_cm: Option<i32>,
    /// Coaster stats, present only for Roller Coasters.
    // See ADR 0005.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coaster: Option<CoasterStatsResource>,
}

/// A Ride Model as exposed by the public API and Inertia pages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RideModelResource {
    #[serde(flatten)]
    pub details: RideModelOption,
    /// Name History in saved order; the last entry is the current name.
    pub name_history: Vec<NameHistoryEntryResource>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RideModelPageResource {
    pub ride_models: Vec<RideModelResource>,
    pub next: Option<String>,
}

impl RideModelOption {
    fn from_ride_model(record: &RideModel, manufacturer_name: &str, coaster: CoasterStats) -> Self {
        Self {
            id: record.id.to_string(),
            name: record.name.clone(),
            manufacturer: ManufacturerRefResource {
                id: record.manufacturer_id.to_string(),
                name: manufacturer_name.to_owned(),
            },
            category: record.category,
            min_height_cm: record.min_height_cm,
            max_height_cm: record.max_height_cm,
            coaster: (record.category == Some(Category::Coaster)).then(|| coaster.into()),
        }
    }
}

impl RideModelResource {
    pub(crate) fn from_ride_model(
        record: &RideModel,
        manufacturer_name: &str,
        names: &[NameHistoryEntry],
        coaster: CoasterStats,
    ) -> Self {
        Self {
            details: RideModelOption::from_ride_model(record, manufacturer_name, coaster),
            name_history: names
                .iter()
                .map(|entry| NameHistoryEntryResource {
                    name: entry.name.clone(),
                    first_used: entry.first_used,
                })
                .collect(),
        }
    }
}

pub(crate) async fn ride_model_names(ids: HashSet<Uuid>) -> laravel::Result<HashMap<Uuid, String>> {
    Ok(RideModel::query()
        .find_many(ids)
        .await?
        .into_iter()
        .map(|record| (record.id, record.name))
        .collect())
}

pub async fn list_options() -> laravel::Result<Vec<RideModelOption>> {
    let rows = RideModel::query()
        .order_by(RideModel::name)
        .order_by(RideModel::id)
        .get()
        .await?;
    let manufacturers =
        manufacturer_names(rows.iter().map(|record| record.manufacturer_id).collect()).await?;
    let coasters = load_coasters(&rows).await?;
    Ok(rows
        .iter()
        .filter_map(|record| {
            let manufacturer = manufacturers.get(&record.manufacturer_id)?;
            Some(RideModelOption::from_ride_model(
                record,
                manufacturer,
                coasters.get(&record.id).copied().unwrap_or_default(),
            ))
        })
        .collect())
}

pub async fn list_manufacturer_ride_models(id: Uuid) -> laravel::Result<Vec<RideModelRefResource>> {
    Ok(RideModel::query()
        .filter(RideModel::manufacturer_id.eq(id))
        .order_by(RideModel::name)
        .order_by(RideModel::id)
        .get()
        .await?
        .into_iter()
        .map(|record| RideModelRefResource {
            id: record.id.to_string(),
            name: record.name,
        })
        .collect())
}

pub async fn current_ride_model(id: Uuid) -> laravel::Result<Option<(RideModelResource, i64)>> {
    let Some(record) = RideModel::find(id).await? else {
        return Ok(None);
    };
    let version = record.version;
    Ok(load_resources(vec![record])
        .await?
        .pop()
        .map(|resource| (resource, version)))
}

async fn load_resources(rows: Vec<RideModel>) -> laravel::Result<Vec<RideModelResource>> {
    let manufacturers =
        manufacturer_names(rows.iter().map(|record| record.manufacturer_id).collect()).await?;
    let names = load_names(rows.iter().map(|record| record.id).collect()).await?;
    let coasters = load_coasters(&rows).await?;
    Ok(rows
        .iter()
        .filter_map(|record| {
            let manufacturer = manufacturers.get(&record.manufacturer_id)?;
            Some(RideModelResource::from_ride_model(
                record,
                manufacturer,
                names.get(&record.id).map_or(&[], Vec::as_slice),
                coasters.get(&record.id).copied().unwrap_or_default(),
            ))
        })
        .collect())
}

async fn load_coasters(rows: &[RideModel]) -> laravel::Result<HashMap<Uuid, CoasterStats>> {
    RideModelCoaster::load_stats(
        rows.iter()
            .filter(|record| record.category == Some(Category::Coaster))
            .map(|record| record.id)
            .collect(),
    )
    .await
}

pub async fn list_ride_models(
    after: Option<Uuid>,
    limit: u64,
    manufacturer: Option<Uuid>,
) -> laravel::Result<RideModelPageResource> {
    let mut query = RideModel::query().order_by(RideModel::id);
    if let Some(after) = after {
        query = query.filter(RideModel::id.gt(after));
    }
    if let Some(manufacturer) = manufacturer {
        query = query.filter(RideModel::manufacturer_id.eq(manufacturer));
    }
    let mut rows = query.limit(limit + 1).get().await?;
    let has_more = rows.len() as u64 > limit;
    rows.truncate(limit as usize);
    let next = rows
        .last()
        .filter(|_| has_more)
        .map(|record| record.id.to_string());
    Ok(RideModelPageResource {
        ride_models: load_resources(rows).await?,
        next,
    })
}
