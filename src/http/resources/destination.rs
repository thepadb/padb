//! Public views of Resorts and standalone Parks. See ADR 0009, ADR 0025.

use std::collections::HashMap;

use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::Serialize;

use super::park::{BrowsePark, BrowseParkPage, browse_resort_parks, load_browse_parks};
use super::resort::{ResortRefResource, ResortResource};
use super::{DEFAULT_LIMIT, ParkResource, load_park_resources};
use crate::models::Park;
use crate::models::resort::{Resort, ResortDetails};

#[derive(Debug, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DestinationResource {
    Resort {
        #[serde(flatten)]
        resort: ResortDestinationResource,
    },
    Park {
        #[serde(flatten)]
        park: ParkResource,
    },
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DestinationPageResource {
    pub destinations: Vec<DestinationResource>,
    pub next: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ResortDestinationResource {
    #[serde(flatten)]
    pub resort: ResortResource,
    pub parks: Vec<ParkResource>,
}

#[derive(Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BrowseDestination {
    Resort {
        #[serde(flatten)]
        resort: ResortRefResource,
    },
    Park {
        #[serde(flatten)]
        park: BrowsePark,
    },
}

#[derive(Serialize, JsonSchema)]
pub struct BrowseDestinationPage {
    pub destinations: Vec<BrowseDestination>,
    pub next: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct BrowseContext {
    pub destinations: BrowseDestinationPage,
    pub park: Option<BrowsePark>,
    pub resort: Option<ResortRefResource>,
    pub resort_parks: Option<BrowseParkPage>,
}

pub async fn browse_destinations(
    country: Option<&str>,
    after: Option<Uuid>,
) -> laravel::Result<BrowseDestinationPage> {
    let (rows, next) = destination_page(after, DEFAULT_LIMIT, country).await?;
    let mut parks = Vec::new();
    let resorts: Vec<_> = rows
        .into_iter()
        .map(|row| match row {
            Destination::Park(park) => {
                parks.push(park);
                None
            }
            Destination::Resort(resort) => Some(ResortRefResource::from(&resort)),
        })
        .collect();
    let mut parks = load_browse_parks(parks).await?.into_iter();
    let destinations = resorts
        .into_iter()
        .map(|resort| match resort {
            Some(resort) => BrowseDestination::Resort { resort },
            None => BrowseDestination::Park {
                park: parks.next().expect("loaded standalone Park"),
            },
        })
        .collect();
    Ok(BrowseDestinationPage { destinations, next })
}

pub async fn browse_park(id: Uuid) -> laravel::Result<BrowseContext> {
    let park = Park::find_or_fail(id).await?;
    let destinations = browse_destinations(Some(&park.country), None).await?;
    let (resort, resort_parks) = if let Some(resort) = park.resort_id {
        let resort_parks = browse_resort_parks(resort, None).await?;
        let resort = Resort::find(resort)
            .await?
            .as_ref()
            .map(ResortRefResource::from);
        (resort, Some(resort_parks))
    } else {
        (None, None)
    };
    let id = id.to_string();
    let loaded_park = if let Some(page) = &resort_parks {
        page.parks.iter().find(|park| park.id == id)
    } else {
        destinations
            .destinations
            .iter()
            .find_map(|destination| match destination {
                BrowseDestination::Park { park } if park.id == id => Some(park),
                _ => None,
            })
    };
    let park = match loaded_park {
        Some(park) => Some(park.clone()),
        None => load_browse_parks(vec![park]).await?.pop(),
    };
    Ok(BrowseContext {
        destinations,
        park,
        resort,
        resort_parks,
    })
}

pub async fn browse_resort(id: Uuid, country: &str) -> laravel::Result<BrowseContext> {
    Ok(BrowseContext {
        destinations: browse_destinations(Some(country), None).await?,
        park: None,
        resort: None,
        resort_parks: Some(browse_resort_parks(id, None).await?),
    })
}

pub(super) enum Destination {
    Resort(Resort),
    Park(Park),
}

impl Destination {
    fn id(&self) -> Uuid {
        match self {
            Self::Resort(resort) => resort.id,
            Self::Park(park) => park.id,
        }
    }
}

pub(super) async fn destination_page(
    after: Option<Uuid>,
    limit: u64,
    country: Option<&str>,
) -> laravel::Result<(Vec<Destination>, Option<String>)> {
    let mut parks = Park::query().filter(Park::resort_id.is_null());
    let mut resorts = Resort::query();
    if let Some(country) = country {
        parks = parks.filter(Park::country.eq(country));
        resorts = resorts.filter(Resort::country.eq(country));
    }
    if let Some(after) = after {
        parks = parks.filter(Park::id.gt(after));
        resorts = resorts.filter(Resort::id.gt(after));
    }
    let parks = parks.order_by(Park::id).limit(limit + 1).get().await?;
    let resorts = resorts.order_by(Resort::id).limit(limit + 1).get().await?;
    let mut rows: Vec<_> = parks
        .into_iter()
        .map(Destination::Park)
        .chain(resorts.into_iter().map(Destination::Resort))
        .collect();
    rows.sort_unstable_by_key(Destination::id);
    let has_more = rows.len() as u64 > limit;
    rows.truncate(limit as usize);
    let next = rows
        .last()
        .filter(|_| has_more)
        .map(|row| row.id().to_string());
    Ok((rows, next))
}

pub async fn list_destinations(
    after: Option<Uuid>,
    limit: u64,
    country: Option<&str>,
) -> laravel::Result<DestinationPageResource> {
    let (rows, next) = destination_page(after, limit, country).await?;
    let (mut parks, mut resorts) = (Vec::new(), Vec::new());
    for row in rows {
        match row {
            Destination::Park(park) => parks.push(park),
            Destination::Resort(resort) => resorts.push(resort),
        }
    }
    let resort_ids: Vec<_> = resorts.iter().map(|resort| resort.id).collect();
    let mut details = ResortDetails::load(resort_ids.clone()).await?;
    if !resort_ids.is_empty() {
        parks.extend(
            Park::query()
                .filter(Park::resort_id.is_in(resort_ids))
                .order_by(Park::name)
                .order_by(Park::id)
                .get()
                .await?,
        );
    }
    let mut grouped = HashMap::<String, Vec<ParkResource>>::new();
    let mut destinations = Vec::new();
    for (resort_id, park) in parks
        .iter()
        .map(|park| park.resort_id)
        .collect::<Vec<_>>()
        .into_iter()
        .zip(load_park_resources(parks).await?)
    {
        if let Some(id) = resort_id {
            grouped.entry(id.to_string()).or_default().push(park);
        } else {
            destinations.push(DestinationResource::Park { park });
        }
    }
    for resort in resorts {
        let history = details.remove(&resort.id).unwrap_or_default();
        let resort = ResortResource::from_resort(&resort, &history);
        let parks = grouped.remove(&resort.id).unwrap_or_default();
        destinations.push(DestinationResource::Resort {
            resort: ResortDestinationResource { resort, parks },
        });
    }
    destinations.sort_unstable_by(|left, right| {
        fn id(destination: &DestinationResource) -> &str {
            match destination {
                DestinationResource::Park { park } => &park.id,
                DestinationResource::Resort { resort } => &resort.resort.id,
            }
        }
        id(left).cmp(id(right))
    });
    Ok(DestinationPageResource { destinations, next })
}
