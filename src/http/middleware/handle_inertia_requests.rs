use laravel::inertia::{self, IntoProps, Props};
use laravel::prelude::Request;
use schemars::JsonSchema;
use serde::Serialize;

use crate::http::resources::{DEFAULT_LIMIT, ParkPageResource, list_parks};
use crate::models::User;

#[derive(Serialize, JsonSchema)]
pub struct Viewer {
    pub email: String,
    pub username: Option<String>,
}

#[derive(Serialize, JsonSchema, typegen::SharedProps)]
pub struct SharedProps {
    pub name: &'static str,
    pub tree: Option<ParkPageResource>,
    pub viewer: Option<Viewer>,
}

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let tree = list_parks(None, DEFAULT_LIMIT, None).await.ok();
        let viewer = request.user::<User>().await?.and_then(|user| {
            Some(Viewer {
                username: user
                    .has_completed_onboarding()
                    .then_some(user.username)
                    .flatten(),
                email: user.email?,
            })
        });
        Ok(SharedProps {
            name: crate::app::NAME,
            tree,
            viewer,
        }
        .into_props()?)
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}
