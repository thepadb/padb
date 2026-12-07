use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{parks, sign_in_link, welcome};
use laravel::http::middleware::ValidateSignature;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.get("/parks/{park}", parks::show);
    route.post("/sign-in-link", sign_in_link::store);
    route.get("/sign-in-link/{token}", sign_in_link::show).middleware(ValidateSignature);
    route.get("/me", async |auth: laravel::auth::Auth<crate::models::User>| -> laravel::Result<String> {
        Ok(auth.user().await?.map(|u| u.email).unwrap_or_else(|| "guest".into()))
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
