pub mod changes;
pub mod contributors;
pub mod countries;
pub mod destinations;
pub mod districts;
pub mod events;
pub mod health;
pub mod hotels;
pub mod manufacturers;
pub mod meet_and_greets;
pub mod operators;
pub mod parks;
pub mod resorts;
pub mod restaurants;
pub mod ride_models;
pub mod rides;
pub mod shops;
pub mod shows;
mod simple_placed;
pub mod walk_throughs;

use std::collections::HashSet;

use laravel::axum::extract::{Query as RawQuery, rejection::QueryRejection};
use laravel::http::{Json, Request, StatusCode};
use laravel::str::Uuid;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::http::resources::{DEFAULT_LIMIT, ErrorBody, MAX_LIMIT};
use crate::models::Country;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RevisionQuery {
    /// Cursor from the previous page's `next` field.
    pub after: Option<String>,
    /// Maximum number of Revisions to return (1 to 100, default 50).
    #[schemars(
        with = "Option<u64>",
        range(min = 1, max = 100),
        default = "default_limit"
    )]
    pub limit: Option<String>,
}

const fn default_limit() -> Option<u64> {
    Some(DEFAULT_LIMIT)
}

type ApiError = (StatusCode, Json<ErrorBody>);
pub(super) type ApiResult<T> = Result<Json<T>, ApiError>;

fn bad_request(message: impl Into<String>) -> ApiError {
    (
        StatusCode::BAD_REQUEST,
        Json(ErrorBody {
            error: message.into(),
        }),
    )
}

fn not_found(message: impl Into<String>) -> ApiError {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorBody {
            error: message.into(),
        }),
    )
}

fn revision_paging(
    query: Result<RawQuery<RevisionQuery>, QueryRejection>,
) -> Result<(Option<Uuid>, u64), ApiError> {
    let RawQuery(query) = query.map_err(|error| bad_request(error.body_text()))?;
    paging(query.after, query.limit)
}

fn paging(after: Option<String>, limit: Option<String>) -> Result<(Option<Uuid>, u64), ApiError> {
    let after = after
        .map(|raw| {
            Uuid::parse_str(&raw).map_err(|_| bad_request(format!("{raw:?} is not a cursor")))
        })
        .transpose()?;
    let limit = match limit {
        None => DEFAULT_LIMIT,
        Some(raw) => raw
            .parse::<u64>()
            .ok()
            .filter(|n| (1..=MAX_LIMIT).contains(n))
            .ok_or_else(|| {
                bad_request(format!(
                    "limit must be a whole number from 1 to {MAX_LIMIT}, not {raw:?}"
                ))
            })?,
    };
    Ok((after, limit))
}

/// Refuses a repeated parameter, or one of `keys` left blank.
fn strict_params(request: &Request, keys: &[&str]) -> Result<(), ApiError> {
    if let Some(raw_query) = request.uri().query() {
        let mut seen = HashSet::new();
        for pair in raw_query.split('&').filter(|part| !part.is_empty()) {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            if !seen.insert(key) {
                return Err(bad_request(format!("repeated parameter {key:?}")));
            }
            if keys.contains(&key) && value.is_empty() {
                return Err(bad_request(format!("{key} must not be blank")));
            }
        }
    }
    Ok(())
}

fn country_paging<T>(
    query: Result<RawQuery<T>, QueryRejection>,
    request: &Request,
    fields: impl FnOnce(T) -> (Option<String>, Option<String>, Option<String>),
) -> Result<(Option<Uuid>, u64, Option<Country>), ApiError> {
    strict_params(request, &["after", "limit", "country"])?;
    let RawQuery(params) = query.map_err(|error| bad_request(error.body_text()))?;
    let (after, limit, country) = fields(params);
    let (after, limit) = paging(after, limit)?;
    let country = country
        .map(Country::try_from)
        .transpose()
        .map_err(bad_request)?;
    Ok((after, limit, country))
}
