//! The PADB API: a read-only public router and a private internal router. See ADR 0014

pub mod admin;
mod area;
mod auth;
mod bans;
mod contributor;
mod country;
mod error;
mod moderation;
mod my_revisions;
mod name_history;
mod park_name;
mod parks;
mod partial_date;
mod profile;
mod review;
mod revision;
mod roles;
mod status_history;
pub mod system;

use std::sync::Arc;

use axum::extract::FromRef;
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use sqlx::PgPool;
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};
use utoipa_scalar::{Scalar, Servable};

pub use auth::{Keys, TokenCheck};

/// Public routes, and only these, are documented. See ADR 0014
#[derive(OpenApi)]
#[openapi(
    info(
        title = "Parks & Attractions Database API",
        license(name = "AGPL-3.0-only")
    ),
    paths(
        parks::list_parks,
        parks::get_park,
        parks::list_park_revisions,
        profile::get_contributor_profile,
        profile::list_contributor_revisions
    )
)]
struct PublicApi;

/// Write routes, on the internal port. Never served, on either port: `padb-api openapi internal` prints it for the internal client. See ADR 0014
#[derive(OpenApi)]
#[openapi(
    info(
        title = "Parks & Attractions Database internal API",
        license(name = "AGPL-3.0-only")
    ),
    paths(
        parks::create_park,
        parks::update_park,
        contributor::create_contributor,
        contributor::get_my_contributor,
        contributor::update_my_contributor,
        contributor::delete_my_contributor,
        contributor::accept_terms,
        contributor::promote_contributor,
        contributor::demote_contributor,
        bans::ban_contributor,
        bans::unban_contributor,
        moderation::get_moderation,
        roles::change_role,
        my_revisions::list_my_revisions,
        review::list_revisions,
        review::accept_revision,
        review::reject_revision
    ),
    modifiers(&BearerToken)
)]
struct InternalApi;

/// The website's short-lived JWT from Better Auth's JWT plugin. See ADR 0013
struct BearerToken;

impl Modify for BearerToken {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "bearer",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .bearer_format("JWT")
                    .build(),
            ),
        );
    }
}

/// The version of the contributor terms in force, matching the website's terms page; onboarding, and accepting changed terms, must accept it.
pub const CURRENT_TERMS_VERSION: &str = "2026-12-01";

/// Who the website's tokens are for, matching `internalApiAudience` in the website. See ADR 0013
pub const INTERNAL_API_AUDIENCE: &str = "padb-internal-api";

#[cfg(test)]
mod tests {
    /// The website sends the version its terms page shows (`apps/website/src/lib/terms.ts`); any other is refused.
    #[test]
    fn the_website_shows_the_current_terms() {
        let website = include_str!("../../website/src/lib/terms.ts");
        assert!(
            website.contains(&format!(
                "termsVersion = '{}'",
                super::CURRENT_TERMS_VERSION
            )),
            "apps/website/src/lib/terms.ts doesn't have version {}",
            super::CURRENT_TERMS_VERSION
        );
    }

    /// The website asks Better Auth for tokens with the audience the API checks by default.
    #[test]
    fn the_website_asks_for_the_internal_api_audience() {
        let website = include_str!("../../website/src/lib/auth.server.ts");
        assert!(
            website.contains(&format!(
                "internalApiAudience = '{}'",
                super::INTERNAL_API_AUDIENCE
            )),
            "apps/website/src/lib/auth.server.ts doesn't ask for audience {}",
            super::INTERNAL_API_AUDIENCE
        );
    }
}

/// What the internal router needs beyond the database.
#[derive(Clone)]
pub struct InternalConfig {
    /// Checks the website's tokens. See ADR 0013
    pub tokens: TokenCheck,
    /// The version of the contributor terms onboarding must accept, e.g. `2026-12-01`
    pub terms_version: String,
    /// How far a Contributor's Accepted Revisions must exceed those Rejected, except ones they Withdrew or Rejected
    /// with their record's Removal, for an Accept to pass them through review. See ADR 0013
    pub review_threshold: i64,
}

/// The version of the contributor terms in force.
#[derive(Clone)]
struct TermsVersion(Arc<str>);

/// How far a Contributor's Accepted Revisions must exceed those Rejected, except ones they Withdrew or Rejected with
/// their record's Removal, to leave review. See ADR 0013
#[derive(Clone, Copy)]
struct ReviewThreshold(i64);

/// The review threshold when `REVIEW_THRESHOLD` is unset.
pub const DEFAULT_REVIEW_THRESHOLD: i64 = 10;

#[derive(Clone)]
struct InternalState {
    db: PgPool,
    tokens: TokenCheck,
    terms_version: TermsVersion,
    review_threshold: ReviewThreshold,
}

impl FromRef<InternalState> for PgPool {
    fn from_ref(state: &InternalState) -> Self {
        state.db.clone()
    }
}

impl FromRef<InternalState> for TokenCheck {
    fn from_ref(state: &InternalState) -> Self {
        state.tokens.clone()
    }
}

impl FromRef<InternalState> for TermsVersion {
    fn from_ref(state: &InternalState) -> Self {
        state.terms_version.clone()
    }
}

impl FromRef<InternalState> for ReviewThreshold {
    fn from_ref(state: &InternalState) -> Self {
        state.review_threshold
    }
}

/// The public routes' OpenAPI document, as `/openapi.json` serves it.
pub fn public_openapi() -> utoipa::openapi::OpenApi {
    PublicApi::openapi()
}

/// The internal routes' OpenAPI document. See ADR 0014
pub fn internal_openapi() -> utoipa::openapi::OpenApi {
    InternalApi::openapi()
}

/// Read-only routes, served on the public port.
pub fn public_router(db: PgPool) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/openapi.json", get(|| async { Json(public_openapi()) }))
        .route("/v1/parks", get(parks::list_parks))
        .route("/v1/parks/{id}", get(parks::get_park))
        .route("/v1/parks/{id}/revisions", get(parks::list_park_revisions))
        .route(
            "/v1/contributors/{username}",
            get(profile::get_contributor_profile),
        )
        .route(
            "/v1/contributors/{username}/revisions",
            get(profile::list_contributor_revisions),
        )
        .with_state(db)
        .merge(Scalar::with_url("/docs", public_openapi()))
}

/// Routes that write, served only on the private network. See ADR 0014
pub fn internal_router(db: PgPool, config: InternalConfig) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/parks", post(parks::create_park))
        .route("/parks/{id}", patch(parks::update_park))
        .route("/contributors", post(contributor::create_contributor))
        .route(
            "/contributors/me",
            get(contributor::get_my_contributor)
                .patch(contributor::update_my_contributor)
                .delete(contributor::delete_my_contributor),
        )
        .route("/contributors/me/terms", post(contributor::accept_terms))
        .route(
            "/contributors/{username}/promote",
            post(contributor::promote_contributor),
        )
        .route(
            "/contributors/{username}/demote",
            post(contributor::demote_contributor),
        )
        .route("/contributors/{username}/ban", post(bans::ban_contributor))
        .route(
            "/contributors/{username}/unban",
            post(bans::unban_contributor),
        )
        .route(
            "/contributors/{username}/moderation",
            get(moderation::get_moderation),
        )
        .route("/contributors/{username}/role", post(roles::change_role))
        .route(
            "/contributors/me/revisions",
            get(my_revisions::list_my_revisions),
        )
        .route("/revisions", get(review::list_revisions))
        .route("/revisions/{id}/accept", post(review::accept_revision))
        .route("/revisions/{id}/reject", post(review::reject_revision))
        .with_state(InternalState {
            db,
            tokens: config.tokens,
            terms_version: TermsVersion(config.terms_version.into()),
            review_threshold: ReviewThreshold(config.review_threshold),
        })
}

/// Answers while the process can serve requests.
async fn health() -> &'static str {
    "ok"
}
