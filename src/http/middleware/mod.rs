mod handle_inertia_requests;

use laravel::auth::Auth;
use laravel::http::middleware::TrimStrings;
use laravel::http::{Method, Middleware, Next, middleware};
use laravel::prelude::*;
use laravel::url;

use crate::http::handlers::onboarding::welcome_page;
use crate::models::User;

pub use handle_inertia_requests::HandleInertiaRequests;

pub(crate) struct TrimRequestStrings {
    default: TrimStrings,
    park_names: TrimStrings,
}

impl Default for TrimRequestStrings {
    fn default() -> Self {
        Self {
            default: TrimStrings::default(),
            park_names: TrimStrings::except(["name"]),
        }
    }
}

impl Middleware for TrimRequestStrings {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let path = request.path();
        let saves_park_name = request.method() == Method::POST
            && (path == "/parks"
                || path
                    .strip_prefix("/parks/")
                    .and_then(|path| path.split_once('/'))
                    .is_some_and(|(_, suffix)| suffix == "name"));
        if saves_park_name {
            self.park_names.handle(request, next).await
        } else {
            self.default.handle(request, next).await
        }
    }
}

// See ADR 0013.
#[middleware]
pub async fn check_session_version(
    auth: Auth<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if let Some(user) = auth.user().await?
        && (user.email.is_none()
            || request
                .session()?
                .get::<i64>("session_version")
                .unwrap_or_default()
                != user.session_version)
    {
        auth.logout().await?;
    }
    Ok(next.run(request).await)
}

// See ADR 0013.
#[middleware]
pub async fn require_onboarding(
    auth: Auth<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if !matches!(
        request.path(),
        "/welcome"
            | "/terms"
            | "/sign-out"
            | "/sign-in"
            | "/sign-in-link"
            | "/account/delete"
            | "/health"
    ) && !request.resembles("/verify-email/*")
        && !request.resembles("/sign-in-link/*")
        && !request.path().starts_with("/passkeys/")
        && !request.path().starts_with("/user/passkeys")
        && let Some(user) = auth.user().await?
        && user.terms_accepted_at.is_none()
    {
        let path = request
            .uri()
            .path_and_query()
            .map_or("/", |path| path.as_str());
        return Ok(Redirect::to(url::route(welcome_page, [("redirect", path)])?).into_response());
    }
    Ok(next.run(request).await)
}

// See ADR 0020.
#[middleware]
pub async fn read_only_database(request: Request, next: Next) -> Response {
    if laravel::config().app.env.as_str() == "testing" {
        return next.run(request).await;
    }
    laravel::db::using_connection("read_only", next.run(request)).await
}
