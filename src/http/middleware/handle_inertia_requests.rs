use laravel::inertia::{self, IntoProps, Props};
use laravel::prelude::Request;
use schemars::JsonSchema;
use serde::Serialize;

use crate::http::resources::{DEFAULT_LIMIT, ParkPageResource, list_parks};

#[derive(Serialize, JsonSchema, typegen::SharedProps)]
pub struct SharedProps {
    pub name: &'static str,
    pub tree: Option<ParkPageResource>,
}

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, _: &Request) -> laravel::Result<Props> {
        let tree = list_parks(None, DEFAULT_LIMIT, None).await.ok();
        Ok(SharedProps {
            name: crate::app::NAME,
            tree,
        }
        .into_props()?)
    }
}
