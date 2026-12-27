//! Public view structs and read queries for Resorts. See ADR 0025.

use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::district::{DistrictResource, resort_districts};
use super::hotel::{HotelResource, resort_hotels};
use super::park::OperatorHistoryEntryResource;
use super::{
    NameHistoryEntryResource, ParkResource, StatusHistoryEntryResource, load_park_resources,
};
use crate::models::resort::{Resort, ResortDetails};
use crate::models::{Country, Park};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ResortRefResource {
    pub id: String,
    pub name: String,
}

impl From<&Resort> for ResortRefResource {
    fn from(resort: &Resort) -> Self {
        Self {
            id: resort.id.to_string(),
            name: resort.name.clone(),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ResortResource {
    pub id: String,
    pub name: String,
    pub country: String,
    pub name_history: Vec<NameHistoryEntryResource>,
    pub status_history: Vec<StatusHistoryEntryResource>,
    /// Every Operator in the order recorded; the last is the current Operator.
    pub operator_history: Vec<OperatorHistoryEntryResource>,
}

impl ResortResource {
    pub(crate) fn from_resort(resort: &Resort, details: &ResortDetails) -> Self {
        Self {
            id: resort.id.to_string(),
            name: resort.name.clone(),
            country: resort.country.clone(),
            name_history: details
                .names
                .iter()
                .map(|entry| NameHistoryEntryResource {
                    name: entry.name.clone(),
                    first_used: entry.first_used,
                })
                .collect(),
            status_history: details
                .statuses
                .iter()
                .map(|entry| StatusHistoryEntryResource {
                    status: entry.status,
                    began: entry.began,
                })
                .collect(),
            operator_history: details.operators.iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ResortDetailResource {
    #[serde(flatten)]
    pub resort: ResortResource,
    pub parks: Vec<ParkResource>,
    pub hotels: Vec<HotelResource>,
    pub districts: Vec<DistrictResource>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ResortPageResource {
    pub resorts: Vec<ResortResource>,
    pub next: Option<String>,
}

pub async fn list_resorts(
    after: Option<Uuid>,
    limit: u64,
    country: Option<&Country>,
) -> laravel::Result<ResortPageResource> {
    let mut query = Resort::query().order_by(Resort::id);
    if let Some(country) = country {
        query = query.filter(Resort::country.eq(country.as_str()));
    }
    if let Some(after) = after {
        query = query.filter(Resort::id.gt(after));
    }
    let mut rows = query.limit(limit + 1).get().await?;
    let has_more = rows.len() as u64 > limit;
    if has_more {
        rows.truncate(limit as usize);
    }
    let next = rows
        .last()
        .filter(|_| has_more)
        .map(|resort| resort.id.to_string());
    let details = ResortDetails::load(rows.iter().map(|resort| resort.id).collect()).await?;
    let resorts = rows
        .iter()
        .map(|resort| {
            ResortResource::from_resort(
                resort,
                details.get(&resort.id).unwrap_or(&ResortDetails::default()),
            )
        })
        .collect();
    Ok(ResortPageResource { resorts, next })
}

pub async fn find_resort(id: Uuid) -> laravel::Result<Option<ResortDetailResource>> {
    match Resort::find(id).await? {
        Some(resort) => load_resort(resort).await,
        None => Ok(None),
    }
}

pub(crate) async fn load_resort(resort: Resort) -> laravel::Result<Option<ResortDetailResource>> {
    let mut details = ResortDetails::load(vec![resort.id]).await?;
    let history = details.remove(&resort.id).unwrap_or_default();
    if history.names.is_empty()
        && !Resort::query()
            .filter(Resort::id.eq(resort.id))
            .exists()
            .await?
    {
        return Ok(None);
    }
    let parks = Park::query()
        .filter(Park::resort_id.eq(resort.id))
        .order_by(Park::name)
        .order_by(Park::id)
        .get()
        .await?;
    Ok(Some(ResortDetailResource {
        resort: ResortResource::from_resort(&resort, &history),
        parks: load_park_resources(parks).await?,
        hotels: resort_hotels(resort.id).await?,
        districts: resort_districts(resort.id).await?,
    }))
}
