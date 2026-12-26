//! Public view structs and read query for Countries. See ADR 0009, ADR 0025.

use laravel::db::{self, col};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CountryResource {
    /// Officially assigned ISO 3166-1 alpha-2 country code.
    pub code: String,
    /// Number of Destinations in this country. Until Resorts exist, all are Parks.
    pub destinations: u64,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CountriesResource {
    /// Countries with at least one Destination, ordered by code.
    pub countries: Vec<CountryResource>,
}

pub async fn list_countries() -> laravel::Result<CountriesResource> {
    let rows: Vec<(String, u64)> = db::table("parks")
        .select(("country", col("id").count()))
        .group_by(["country"])
        .order_by("country")
        .get()
        .await?;
    Ok(CountriesResource {
        countries: rows
            .into_iter()
            .map(|(code, destinations)| CountryResource { code, destinations })
            .collect(),
    })
}
