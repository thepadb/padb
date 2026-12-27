//! Public view structs and read queries for Hotels. See ADR 0025.

use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::Serialize;

use super::simple_placed::OwnedBusinesses;
use super::{NameHistoryEntryResource, StatusHistoryEntryResource};
use crate::models::hotel::{Hotel, HotelDetails};
use crate::models::placed::{Owner, OwnerKind};

#[derive(Debug, Serialize, JsonSchema)]
pub struct HotelResource {
    pub id: String,
    pub name: String,
    pub resort_id: String,
    pub name_history: Vec<NameHistoryEntryResource>,
    pub status_history: Vec<StatusHistoryEntryResource>,
}

impl HotelResource {
    pub(crate) fn from_hotel(hotel: &Hotel, details: &HotelDetails) -> Self {
        Self {
            id: hotel.id.to_string(),
            name: hotel.name.clone(),
            resort_id: hotel.resort_id.to_string(),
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
pub struct HotelDetailResource {
    #[serde(flatten)]
    pub hotel: HotelResource,
    #[serde(flatten)]
    pub businesses: OwnedBusinesses,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct HotelPageResource {
    pub hotels: Vec<HotelResource>,
    pub next: Option<String>,
}

pub async fn list_hotels(
    after: Option<Uuid>,
    limit: u64,
    resort_id: Option<Uuid>,
) -> laravel::Result<HotelPageResource> {
    let mut query = Hotel::query().order_by(Hotel::id);
    if let Some(resort_id) = resort_id {
        query = query.filter(Hotel::resort_id.eq(resort_id));
    }
    if let Some(after) = after {
        query = query.filter(Hotel::id.gt(after));
    }
    let mut rows = query.limit(limit + 1).get().await?;
    let has_more = rows.len() as u64 > limit;
    if has_more {
        rows.truncate(limit as usize);
    }
    let next = rows
        .last()
        .filter(|_| has_more)
        .map(|hotel| hotel.id.to_string());
    let hotels = load_hotel_resources(rows).await?;
    Ok(HotelPageResource { hotels, next })
}

pub async fn find_hotel(id: Uuid) -> laravel::Result<Option<HotelDetailResource>> {
    let hotel = match Hotel::find(id).await? {
        Some(hotel) => load_hotel(hotel).await?,
        None => None,
    };
    let Some(hotel) = hotel else {
        return Ok(None);
    };
    Ok(Some(HotelDetailResource {
        hotel,
        businesses: OwnedBusinesses::load(Owner {
            kind: OwnerKind::Hotel,
            id,
        })
        .await?,
    }))
}

pub(crate) async fn load_hotel(hotel: Hotel) -> laravel::Result<Option<HotelResource>> {
    let mut details = HotelDetails::load(vec![hotel.id]).await?;
    let history = details.remove(&hotel.id).unwrap_or_default();
    if history.names.is_empty()
        && !Hotel::query()
            .filter(Hotel::id.eq(hotel.id))
            .exists()
            .await?
    {
        return Ok(None);
    }
    Ok(Some(HotelResource::from_hotel(&hotel, &history)))
}

pub(crate) async fn resort_hotels(resort_id: Uuid) -> laravel::Result<Vec<HotelResource>> {
    let hotels = Hotel::query()
        .filter(Hotel::resort_id.eq(resort_id))
        .order_by(Hotel::name)
        .order_by(Hotel::id)
        .get()
        .await?;
    load_hotel_resources(hotels).await
}

async fn load_hotel_resources(hotels: Vec<Hotel>) -> laravel::Result<Vec<HotelResource>> {
    let mut details = HotelDetails::load(hotels.iter().map(|hotel| hotel.id).collect()).await?;
    Ok(hotels
        .iter()
        .map(|hotel| {
            HotelResource::from_hotel(hotel, &details.remove(&hotel.id).unwrap_or_default())
        })
        .collect())
}
