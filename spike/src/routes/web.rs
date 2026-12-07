use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{parks, sign_in_link, welcome};
use laravel::http::middleware::ValidateSignature;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.get("/parks/{park}", parks::show);
    route.post("/sign-in-link", sign_in_link::store);
    // PROTOTYPE only: sign in or out without a form, for the browser test.
    route.get("/spike-login/{user}", async |auth: laravel::auth::Auth<crate::models::User>, user: crate::models::User| -> laravel::Result<Redirect> {
        auth.login(&user).await?;
        Ok(Redirect::to("/passkeys-demo"))
    });
    route.get("/spike-logout", async |auth: laravel::auth::Auth<crate::models::User>| -> laravel::Result<Redirect> {
        auth.logout().await?;
        Ok(Redirect::to("/passkeys-demo"))
    });
    route.get("/passkeys-demo", async |auth: laravel::auth::Auth<crate::models::User>| -> laravel::Result<laravel::inertia::Page> {
        let email = auth.user().await?.map(|u| u.email);
        Ok(laravel::inertia::render("PasskeysDemo", laravel::inertia::props! { email }))
    });
    route.get("/sign-in-link/{token}", sign_in_link::show).middleware(ValidateSignature);
    route.get("/me", async |auth: laravel::auth::Auth<crate::models::User>| -> laravel::Result<String> {
        Ok(auth.user().await?.map(|u| u.email).unwrap_or_else(|| "guest".into()))
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
