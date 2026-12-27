//! Public view structs and read queries for Districts. See ADR 0025.

use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::Serialize;

use super::simple_placed::OwnedBusinesses;
use super::{NameHistoryEntryResource, StatusHistoryEntryResource};
use crate::models::district::{District, DistrictDetails};
use crate::models::placed::{Owner, OwnerKind};

#[derive(Debug, Serialize, JsonSchema)]
pub struct DistrictResource {
    pub id: String,
    pub name: String,
    pub resort_id: String,
    pub name_history: Vec<NameHistoryEntryResource>,
    pub status_history: Vec<StatusHistoryEntryResource>,
}

impl DistrictResource {
    pub(crate) fn from_district(district: &District, details: &DistrictDetails) -> Self {
        Self {
            id: district.id.to_string(),
            name: district.name.clone(),
            resort_id: district.resort_id.to_string(),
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
        }
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DistrictDetailResource {
    #[serde(flatten)]
    pub district: DistrictResource,
    #[serde(flatten)]
    pub businesses: OwnedBusinesses,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DistrictPageResource {
    pub districts: Vec<DistrictResource>,
    pub next: Option<String>,
}

pub async fn list_districts(
    after: Option<Uuid>,
    limit: u64,
    resort_id: Option<Uuid>,
) -> laravel::Result<DistrictPageResource> {
    let mut query = District::query().order_by(District::id);
    if let Some(resort_id) = resort_id {
        query = query.filter(District::resort_id.eq(resort_id));
    }
    if let Some(after) = after {
        query = query.filter(District::id.gt(after));
    }
    let mut rows = query.limit(limit + 1).get().await?;
    let has_more = rows.len() as u64 > limit;
    if has_more {
        rows.truncate(limit as usize);
    }
    let next = rows
        .last()
        .filter(|_| has_more)
        .map(|district| district.id.to_string());
    let districts = load_district_resources(rows).await?;
    Ok(DistrictPageResource { districts, next })
}

pub async fn find_district(id: Uuid) -> laravel::Result<Option<DistrictDetailResource>> {
    let district = match District::find(id).await? {
        Some(district) => load_district(district).await?,
        None => None,
    };
    let Some(district) = district else {
        return Ok(None);
    };
    Ok(Some(DistrictDetailResource {
        district,
        businesses: OwnedBusinesses::load(Owner {
            kind: OwnerKind::District,
            id,
        })
        .await?,
    }))
}

pub(crate) async fn load_district(district: District) -> laravel::Result<Option<DistrictResource>> {
    let mut details = DistrictDetails::load(vec![district.id]).await?;
    let history = details.remove(&district.id).unwrap_or_default();
    if history.names.is_empty()
        && !District::query()
            .filter(District::id.eq(district.id))
            .exists()
            .await?
    {
        return Ok(None);
    }
    Ok(Some(DistrictResource::from_district(&district, &history)))
}

pub(crate) async fn resort_districts(resort_id: Uuid) -> laravel::Result<Vec<DistrictResource>> {
    let districts = District::query()
        .filter(District::resort_id.eq(resort_id))
        .order_by(District::name)
        .order_by(District::id)
        .get()
        .await?;
    load_district_resources(districts).await
}

async fn load_district_resources(
    districts: Vec<District>,
) -> laravel::Result<Vec<DistrictResource>> {
    let mut details =
        DistrictDetails::load(districts.iter().map(|district| district.id).collect()).await?;
    Ok(districts
        .iter()
        .map(|district| {
            DistrictResource::from_district(
                district,
                &details.remove(&district.id).unwrap_or_default(),
            )
        })
        .collect())
}
