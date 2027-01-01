use laravel::axum::extract::{Query as RawQuery, rejection::QueryRejection};
use laravel::http::{Json, Request};
use schemars::JsonSchema;
use serde::Deserialize;

use super::{ApiResult, country_paging, default_limit};
use crate::http::resources::destination::{DestinationPageResource, list_destinations};
use crate::models::Country;

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListDestinationsQuery {
    /// Cursor from the previous page's `next` field (UUIDv7).
    pub after: Option<String>,
    /// Maximum number of Destinations to return (1 to 100, default 50).
    #[schemars(with = "Option<u64>", default = "default_limit")]
    #[schemars(range(min = 1, max = 100))]
    pub limit: Option<String>,
    /// Filter by country code: ISO 3166-1 alpha-2, or ISO 3166-2 for the countries of the UK (`GB-ENG`, `GB-NIR`, `GB-SCT`, `GB-WLS`).
    #[schemars(with = "Option<Country>")]
    pub country: Option<String>,
}

pub async fn index(
    query: Result<RawQuery<ListDestinationsQuery>, QueryRejection>,
    request: Request,
) -> laravel::Result<ApiResult<DestinationPageResource>> {
    let (after, limit, country) = match country_paging(query, &request, |params| {
        (params.after, params.limit, params.country)
    }) {
        Ok(paging) => paging,
        Err(error) => return Ok(Err(error)),
    };
    let page = list_destinations(after, limit, country.as_ref().map(Country::as_str)).await?;
    Ok(Ok(Json(page)))
}
