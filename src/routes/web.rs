use laravel::http::middleware::{PreventRequestForgery, Throttle, ValidateSignature};
use laravel::prelude::*;
use laravel::time::ToSpan;

use crate::http::handlers::{
    accounts, api::health, contributors, dev_components, home, moderation, not_found, onboarding,
    parks, passkeys, review, settings,
};
use crate::models::User;

pub fn routes(route: &mut Router, development: bool) {
    route.get("/", home::show);
    route.get("/parks", parks::index);
    route
        .get("/parks/new", parks::new_park)
        .middleware(parks::require_park_contributor);
    route
        .post("/parks", parks::store)
        .middleware(parks::require_park_contributor);
    route
        .post("/parks/{park}/name", parks::change_name)
        .middleware(parks::require_park_contributor);
    route
        .post("/parks/{park}/country", parks::change_country)
        .middleware(parks::require_park_contributor);
    route
        .post("/parks/{park}/status", parks::change_status)
        .middleware(parks::require_park_contributor);
    route
        .post("/parks/{park}/areas", parks::change_areas)
        .middleware(parks::require_park_contributor);
    route
        .post("/parks/{park}/name-history", parks::change_name_history)
        .middleware(parks::require_park_contributor);
    route
        .post("/parks/{park}/status-history", parks::change_status_history)
        .middleware(parks::require_park_contributor);
    route.get("/parks/{park}", parks::show);
    route.get("/contributors/{username}", contributors::show);
    route.post("/contributors/{username}/ban", moderation::ban);
    route.post("/contributors/{username}/unban", moderation::unban);
    route.post("/contributors/{username}/role", moderation::change_role);
    route.post("/contributors/{username}/promote", moderation::promote);
    route.post("/contributors/{username}/demote", moderation::demote);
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
    route.get("/settings", settings::show);
    route.get("/settings/revisions", settings::revisions);
    route.get("/review", review::show);
    route.post("/revisions/{revision}/accept", review::accept);
    route.post("/revisions/{revision}/reject", review::reject);
    route.post("/revisions/{revision}/withdraw", review::withdraw);
    route.post("/review/{revision}/withdraw", review::withdraw_from_review);
    route.post("/settings/username", settings::rename);
    route.post("/settings/password", settings::change_password);
    route.post(
        "/settings/sign-out-everywhere",
        settings::sign_out_everywhere,
    );
    route.post("/account/delete", settings::delete_account);
    let throttle = || Throttle::per(crate::app::PASSKEY_ATTEMPTS_PER_MINUTE, 1.minutes());
    route
        .get("/passkeys/login/options", passkeys::login_options)
        .middleware(throttle());
    route
        .post("/passkeys/login", passkeys::login)
        .middleware(throttle());
    route
        .get(
            "/user/passkeys/options",
            laravel_passkey::http::registration_options::<User>,
        )
        .middleware(passkeys::manage)
        .middleware(throttle());
    route
        .post("/user/passkeys", laravel_passkey::http::store::<User>)
        .middleware(passkeys::manage)
        .middleware(throttle());
    route
        .delete("/user/passkeys/{passkey}", passkeys::remove)
        .middleware(passkeys::manage);
    route.get("/terms", onboarding::terms_page);
    route.get("/accept-terms", onboarding::accept_terms_page);
    route.post("/accept-terms", onboarding::accept_terms);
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
