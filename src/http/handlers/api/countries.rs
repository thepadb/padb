use laravel::http::Json;

use crate::http::resources::country::{CountriesResource, list_countries};

/// List countries with at least one Destination and their Destination counts.
pub async fn index() -> laravel::Result<Json<CountriesResource>> {
    Ok(Json(list_countries().await?))
}
