//! Public view structs and read queries for Manufacturers. See ADR 0025.

use std::collections::{HashMap, HashSet};

use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::http::resources::NameHistoryEntryResource;
use crate::models::manufacturer::load_names;
use crate::models::{Manufacturer, NameHistoryEntry};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ManufacturerRefResource {
    pub id: String,
    pub name: String,
}

impl From<Manufacturer> for ManufacturerRefResource {
    fn from(manufacturer: Manufacturer) -> Self {
        Self {
            id: manufacturer.id.to_string(),
            name: manufacturer.name,
        }
    }
}

pub(crate) async fn manufacturer_names(
    ids: HashSet<Uuid>,
) -> laravel::Result<HashMap<Uuid, String>> {
    Ok(Manufacturer::query()
        .find_many(ids)
        .await?
        .into_iter()
        .map(|record| (record.id, record.name))
        .collect())
}

/// A Manufacturer as exposed by the public API and Inertia pages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ManufacturerResource {
    /// UUIDv7 identifier.
    pub id: String,
    /// Current name.
    pub name: String,
    /// Country code: ISO 3166-1 alpha-2, or ISO 3166-2 for the countries of the UK (`GB-ENG`, `GB-NIR`, `GB-SCT`, `GB-WLS`), or null if unknown.
    pub country: Option<String>,
    /// Name History in saved order; the last entry is the current name.
    pub name_history: Vec<NameHistoryEntryResource>,
}

/// One page of Manufacturers from `/api/v1/manufacturers`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ManufacturerPageResource {
    /// Manufacturers on this page, oldest first.
    pub manufacturers: Vec<ManufacturerResource>,
    /// Cursor to pass as `after` for the next page, or null when the list ends.
    pub next: Option<String>,
}

impl ManufacturerResource {
    pub(crate) fn from_manufacturer(
        manufacturer: &Manufacturer,
        names: &[NameHistoryEntry],
    ) -> Self {
        Self {
            id: manufacturer.id.to_string(),
            name: manufacturer.name.clone(),
            country: manufacturer.country.clone(),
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

pub async fn current_manufacturer(
    id: Uuid,
) -> laravel::Result<Option<(ManufacturerResource, i64)>> {
    let Some(manufacturer) = Manufacturer::find(id).await? else {
        return Ok(None);
    };
    let mut names = load_names(vec![id]).await?;
    let Some(names) = names.remove(&id) else {
        return Ok(None);
    };
    Ok(Some((
        ManufacturerResource::from_manufacturer(&manufacturer, &names),
        manufacturer.version,
    )))
}

pub async fn list_manufacturers(
    after: Option<Uuid>,
    limit: u64,
) -> laravel::Result<ManufacturerPageResource> {
    let mut query = Manufacturer::query().order_by(Manufacturer::id);
    if let Some(after) = after {
        query = query.filter(Manufacturer::id.gt(after));
    }
    let mut rows = query.limit(limit + 1).get().await?;
    let has_more = rows.len() as u64 > limit;
    rows.truncate(limit as usize);
    let next = if has_more {
        rows.last().map(|record| record.id.to_string())
    } else {
        None
    };
    let names = load_names(rows.iter().map(|record| record.id).collect()).await?;
    let manufacturers = rows
        .iter()
        .map(|record| {
            ManufacturerResource::from_manufacturer(
                record,
                names.get(&record.id).map_or(&[], Vec::as_slice),
            )
        })
        .collect();
    Ok(ManufacturerPageResource {
        manufacturers,
        next,
    })
}
