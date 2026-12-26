use laravel::head::{self, Head};
use laravel::inertia::Page;
use schemars::JsonSchema;
use serde::Serialize;

use crate::http::resources::DEFAULT_LIMIT;
use crate::http::resources::destination::{DestinationResource, list_destinations};

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Destinations/Index")]
pub struct DestinationsIndexProps {
    pub destinations: Vec<DestinationResource>,
    pub next: Option<String>,
}

pub async fn index() -> laravel::Result<Page> {
    let page = list_destinations(None, DEFAULT_LIMIT, None).await?;
    head::merge(Head::new().title("Destinations"));
    Ok(typegen::render(DestinationsIndexProps {
        destinations: page.destinations,
        next: page.next,
    }))
}
