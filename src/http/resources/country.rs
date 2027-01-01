//! Public view structs and read query for Countries. See ADR 0009, ADR 0025.

use std::collections::BTreeMap;

use laravel::db::{self, col};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CountryResource {
    /// Country code: ISO 3166-1 alpha-2, or ISO 3166-2 for the countries of the UK (`GB-ENG`, `GB-NIR`, `GB-SCT`, `GB-WLS`).
    pub code: String,
    /// Number of Resorts and standalone Parks in this country.
    pub destinations: u64,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct CountriesResource {
    /// Countries with at least one Destination, ordered by code.
    pub countries: Vec<CountryResource>,
}

pub async fn list_countries() -> laravel::Result<CountriesResource> {
    let standalone_parks = db::table("parks")
        .filter(col("resort_id").is_null())
        .select(("country", col("id").count()))
        .group_by(["country"]);
    let resorts = db::table("resorts")
        .select(("country", col("id").count()))
        .group_by(["country"]);
    let rows: Vec<(String, u64)> = db::union_all([standalone_parks, resorts]).get().await?;
    let mut counts = BTreeMap::new();
    for (code, count) in rows {
        *counts.entry(code).or_default() += count;
    }
    Ok(CountriesResource {
        countries: counts
            .into_iter()
            .map(|(code, destinations)| CountryResource { code, destinations })
            .collect(),
    })
}
