//! Public view structs and read queries for Events. See ADR 0025.

use std::collections::HashMap;

use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::Serialize;

use crate::http::resources::{DEFAULT_LIMIT, NameHistoryEntryResource};
use crate::models::event::load_names;
use crate::models::{Event, NameHistoryEntry, Park, Season};

use super::ride::RideParkResource;

/// An Event as exposed by the public API and Inertia pages.
#[derive(Serialize, JsonSchema)]
pub struct EventResource {
    /// UUIDv7 identifier.
    pub id: String,
    pub name: String,
    pub park: RideParkResource,
    pub season: Season,
    /// Name History in saved order; the last entry is the current name.
    pub name_history: Vec<NameHistoryEntryResource>,
}

#[derive(Serialize, JsonSchema)]
pub struct EventPageResource {
    /// Events on this page, oldest first.
    pub events: Vec<EventResource>,
    /// Cursor to pass as `after` for the next page, or null when the list ends.
    pub next: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct EventSummaryResource {
    pub id: String,
    pub name: String,
    pub season: Season,
}

#[derive(Serialize, JsonSchema)]
pub struct BrowseEventPage {
    events: Vec<EventSummaryResource>,
    next: Option<String>,
}

impl From<Event> for EventSummaryResource {
    fn from(event: Event) -> Self {
        Self {
            id: event.id.to_string(),
            name: event.name,
            season: event.season,
        }
    }
}

impl EventResource {
    pub(crate) fn from_event(event: &Event, park_name: &str, names: &[NameHistoryEntry]) -> Self {
        Self {
            id: event.id.to_string(),
            name: event.name.clone(),
            park: RideParkResource {
                id: event.park_id.to_string(),
                name: park_name.to_owned(),
            },
            season: event.season,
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

pub async fn current_event(id: Uuid) -> laravel::Result<Option<(EventResource, i64)>> {
    let Some(event) = Event::find(id).await? else {
        return Ok(None);
    };
    let version = event.version;
    let resource = resources(vec![event]).await?.pop();
    Ok(resource.map(|resource| (resource, version)))
}

pub async fn list_events(
    after: Option<Uuid>,
    limit: u64,
    park: Option<Uuid>,
    season: Option<Season>,
) -> laravel::Result<EventPageResource> {
    let (rows, next) = page(after, limit, park, season).await?;
    Ok(EventPageResource {
        events: resources(rows).await?,
        next,
    })
}

pub async fn list_park_events(id: Uuid) -> laravel::Result<Vec<EventSummaryResource>> {
    Ok(Event::query()
        .filter(Event::park_id.eq(id))
        .order_by(Event::name)
        .order_by(Event::id)
        .get()
        .await?
        .into_iter()
        .map(EventSummaryResource::from)
        .collect())
}

pub async fn browse_events(park: Uuid, after: Option<Uuid>) -> laravel::Result<BrowseEventPage> {
    let (events, next) = page(after, DEFAULT_LIMIT, Some(park), None).await?;
    Ok(BrowseEventPage {
        events: events.into_iter().map(EventSummaryResource::from).collect(),
        next,
    })
}

async fn page(
    after: Option<Uuid>,
    limit: u64,
    park: Option<Uuid>,
    season: Option<Season>,
) -> laravel::Result<(Vec<Event>, Option<String>)> {
    let mut query = Event::query().order_by(Event::id);
    if let Some(after) = after {
        query = query.filter(Event::id.gt(after));
    }
    if let Some(park) = park {
        query = query.filter(Event::park_id.eq(park));
    }
    if let Some(season) = season {
        query = query.filter(Event::season.eq(season));
    }
    let mut rows = query.limit(limit + 1).get().await?;
    let has_more = rows.len() > limit as usize;
    rows.truncate(limit as usize);
    let next = rows
        .last()
        .filter(|_| has_more)
        .map(|event| event.id.to_string());
    Ok((rows, next))
}

async fn resources(events: Vec<Event>) -> laravel::Result<Vec<EventResource>> {
    let names = load_names(events.iter().map(|event| event.id).collect()).await?;
    let parks = park_names(&events).await?;
    Ok(events
        .iter()
        .map(|event| {
            EventResource::from_event(
                event,
                parks.get(&event.park_id).map_or("", String::as_str),
                names.get(&event.id).map_or(&[], Vec::as_slice),
            )
        })
        .collect())
}

pub(crate) async fn park_names(events: &[Event]) -> laravel::Result<HashMap<Uuid, String>> {
    if events.is_empty() {
        return Ok(HashMap::new());
    }
    let ids: Vec<_> = events.iter().map(|event| event.park_id).collect();
    Ok(Park::query()
        .find_many(ids)
        .await?
        .into_iter()
        .map(|park| (park.id, park.name))
        .collect())
}
