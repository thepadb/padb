use laravel::http::middleware::{PreventRequestForgery, ValidateSignature};
use laravel::prelude::*;

use crate::http::handlers::{
    accounts, api::health, dev_components, home, not_found, onboarding, parks,
};

pub fn routes(route: &mut Router, development: bool) {
    route.get("/", home::show);
    route.get("/parks", parks::index);
    route.get("/parks/{park}", parks::show);
    route.get("/sign-up", accounts::sign_up_page);
    route.post("/sign-up", accounts::sign_up);
    route.get("/sign-in", accounts::sign_in_page);
    route.post("/sign-in", accounts::sign_in);
    route.get("/sign-in-link", accounts::sign_in_link_page);
    route.post("/sign-in-link", accounts::request_sign_in_link);
    route.get("/sign-in-link/{token}", accounts::consume_sign_in_link);
    route.post("/sign-in-link/{token}", accounts::confirm_sign_in_link);
    route.post("/sign-out", accounts::sign_out);
    route.get("/forgot-password", accounts::forgot_password_page);
    route.post("/forgot-password", accounts::request_password_reset);
    route.get("/reset-password/{token}", accounts::reset_password_page);
    route.post("/reset-password", accounts::reset_password);
    route.get("/welcome", onboarding::welcome_page);
    route.post("/welcome", onboarding::onboard);
    route.get("/terms", onboarding::terms_page);
    route.get("/check-your-email", accounts::check_your_email);
    route
        .get("/verify-email/{token}", accounts::verify_email)
        .middleware(ValidateSignature);
    route
        .post("/verify-email/{token}", accounts::confirm_verify_email)
        .middleware(ValidateSignature);
    route.get("/health", || async { health::show().await });
    // See ADR 0025.
    route.get("/docs/api", laravel_openapi::docs_ui);
    route.get("/docs/api.json", laravel_openapi::docs_json);
    if development {
        route.get("/dev/components", || async { dev_components::show().await });
    }
    route
        .fallback(not_found::show)
        .without_middleware::<PreventRequestForgery>();
}
