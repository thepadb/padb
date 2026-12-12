//! Web page handlers for Parks list and single Park pages. See ADR 0025, ADR 0026.

use laravel::head::{self, Head};
use laravel::http::Query;
use laravel::inertia::Page;
use laravel::routing::Params;
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::http::handlers::not_found;
use crate::http::resources::{DEFAULT_LIMIT, ParkResource, find_park, list_parks};
use crate::models::Country;

#[laravel::query]
pub struct ParksIndexQuery {
    pub country: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ParkSlugPath {
    pub park: String,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Parks/Index")]
pub struct ParksIndexProps {
    pub parks: Vec<ParkResource>,
    pub next: Option<String>,
    pub country: Option<String>,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Parks/Show")]
pub struct ParkShowProps {
    pub park: ParkResource,
}

/// Extracts the UUIDv7 from `<uuid>` or `<uuid>-<slug>`.
fn parse_park_id(param: &str) -> Option<Uuid> {
    let prefix = if param.len() == 36 {
        param
    } else if param.len() > 36 && param.as_bytes().get(36) == Some(&b'-') {
        param.get(..36)?
    } else {
        return None;
    };
    Uuid::parse_str(prefix).ok()
}

pub async fn index(Query(query): Query<ParksIndexQuery>) -> laravel::Result<Page> {
    let country = query.country.and_then(|code| Country::try_from(code).ok());
    let page = list_parks(None, DEFAULT_LIMIT, country.as_ref()).await?;
    head::merge(Head::new().title("Parks"));
    Ok(typegen::render(ParksIndexProps {
        parks: page.parks,
        next: page.next,
        country: country.map(|c| c.to_string()),
    }))
}

pub async fn show(Params(path): Params<ParkSlugPath>) -> laravel::Result<Page> {
    let Some(id) = parse_park_id(&path.park) else {
        return Ok(not_found::show().await);
    };
    let Some(park) = find_park(id).await? else {
        return Ok(not_found::show().await);
    };
    head::merge(Head::new().title(park.name.clone()));
    Ok(typegen::render(ParkShowProps { park }))
}
