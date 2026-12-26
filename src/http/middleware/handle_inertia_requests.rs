use laravel::inertia::{self, IntoProps, Props};
use laravel::prelude::Request;
use schemars::JsonSchema;
use serde::Serialize;

use crate::http::resources::country::list_countries;
use crate::models::CURRENT_TERMS_VERSION;
use crate::models::User;

#[derive(Serialize, JsonSchema)]
pub struct Viewer {
    pub email: String,
    pub username: Option<String>,
    #[serde(rename = "needsTerms")]
    pub needs_terms: bool,
    pub can_review: bool,
}

#[derive(Serialize, JsonSchema, typegen::SharedProps)]
pub struct SharedProps {
    pub name: &'static str,
    pub tree: Option<Vec<String>>,
    pub viewer: Option<Viewer>,
    #[serde(rename = "termsVersion")]
    pub terms_version: &'static str,
}

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let viewer = request.user::<User>().await?.and_then(|user| {
            Some(Viewer {
                needs_terms: user.needs_terms(),
                can_review: user.can_review(),
                username: user
                    .has_completed_onboarding()
                    .then_some(user.username)
                    .flatten(),
                email: user.email?,
            })
        });
        let mut props = SharedProps {
            name: crate::app::NAME,
            tree: None,
            viewer,
            terms_version: CURRENT_TERMS_VERSION,
        }
        .into_props()?;
        props.insert(
            "tree",
            inertia::lazy(async || match list_countries().await {
                Ok(list) => Some(
                    list.countries
                        .into_iter()
                        .map(|country| country.code)
                        .collect::<Vec<_>>(),
                ),
                Err(error) => {
                    laravel::report(error);
                    None
                }
            }),
        );
        Ok(props)
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}
