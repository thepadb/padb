use laravel::axum::extract::{Query as RawQuery, rejection::QueryRejection};
use laravel::http::{IntoResponse, Json, Response, StatusCode};
use laravel::routing::Params;
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::http::handlers::events::EventPath;
use crate::http::resources::event::{EventPageResource, current_event, list_events};
use crate::http::resources::{RevisionPage, RevisionScope, list_revisions, record_removed_at};
use crate::models::{Event, RecordType, Season};

use super::{
    ApiResult, RevisionQuery, bad_request, default_limit, not_found, paging, revision_paging,
};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListEventsQuery {
    /// Cursor from the previous page's `next` field.
    pub after: Option<String>,
    /// Maximum number of Events to return (1 to 100, default 50).
    #[schemars(
        with = "Option<u64>",
        range(min = 1, max = 100),
        default = "default_limit"
    )]
    pub limit: Option<String>,
    /// Return only Events at this Park (UUID).
    pub park: Option<String>,
    /// Return only Events in this Season.
    pub season: Option<Season>,
}

#[derive(Serialize, JsonSchema)]
pub struct EventRemoved {
    error: &'static str,
    removed_at: String,
}

pub async fn index(
    query: Result<RawQuery<ListEventsQuery>, QueryRejection>,
) -> laravel::Result<ApiResult<EventPageResource>> {
    let RawQuery(query) = match query {
        Ok(query) => query,
        Err(error) => return Ok(Err(bad_request(error.body_text()))),
    };
    let (after, limit) = match paging(query.after, query.limit) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };
    let park = match query.park {
        Some(raw) => match Uuid::parse_str(&raw) {
            Ok(id) => Some(id),
            Err(_) => return Ok(Err(bad_request(format!("{raw:?} is not a Park ID")))),
        },
        None => None,
    };
    Ok(Ok(Json(
        list_events(after, limit, park, query.season).await?,
    )))
}

pub async fn show(Params(path): Params<EventPath>) -> laravel::Result<Response> {
    let Ok(id) = Uuid::parse_str(&path.event) else {
        return Ok(bad_request(format!("{:?} is not an Event ID", path.event)).into_response());
    };
    if let Some((event, _)) = current_event(id).await? {
        return Ok(Json(event).into_response());
    }
    if let Some(removed_at) = record_removed_at(RecordType::Event, id).await? {
        return Ok((
            StatusCode::GONE,
            Json(EventRemoved {
                error: "This Event was removed.",
                removed_at,
            }),
        )
            .into_response());
    }
    Ok(not_found("Event not found").into_response())
}

pub async fn revisions(
    Params(path): Params<EventPath>,
    query: Result<RawQuery<RevisionQuery>, QueryRejection>,
) -> laravel::Result<ApiResult<RevisionPage>> {
    let (after, limit) = match revision_paging(query) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };
    let Ok(id) = Uuid::parse_str(&path.event) else {
        return Ok(Err(bad_request(format!(
            "{:?} is not an Event ID",
            path.event
        ))));
    };
    if Event::find(id).await?.is_none() && record_removed_at(RecordType::Event, id).await?.is_none()
    {
        return Ok(Err(not_found("Event not found")));
    }
    Ok(Ok(Json(
        list_revisions(RevisionScope::Record(RecordType::Event, id), after, limit).await?,
    )))
}
