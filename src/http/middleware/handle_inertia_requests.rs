use laravel::inertia::{self, IntoProps, Props};
use laravel::prelude::Request;
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Serialize, JsonSchema, typegen::SharedProps)]
pub struct SharedProps {
    pub name: &'static str,
}

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, _: &Request) -> laravel::Result<Props> {
        Ok(SharedProps {
            name: crate::app::NAME,
        }
        .into_props()?)
    }
}
