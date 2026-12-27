use std::net::{IpAddr, Ipv6Addr};
use std::num::NonZeroU32;

use laravel::http::header::WWW_AUTHENTICATE;
use laravel::http::middleware::Throttle;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::rate_limit::TooManyAttempts;

use crate::http::resources::ErrorBody;
use crate::models::ApiKey;

pub struct ApiRateLimitConfig {
    pub requests_per_minute: NonZeroU32,
    pub keyed_requests_per_minute: NonZeroU32,
}

#[derive(Clone)]
struct BrokenApiKey;

fn is_public_api(request: &Request) -> bool {
    let path = request.path();
    path == "/api/v1" || path.starts_with("/api/v1/")
}

// See ADR 0020.
#[middleware]
pub async fn throttle_public_api(mut request: Request, next: Next) -> laravel::Result<Response> {
    if !is_public_api(&request) {
        return Ok(next.run(request).await);
    }

    let owner = match request.bearer_token() {
        Some(key) => Some(ApiKey::authenticate(key).await?),
        None => None,
    };
    let config = laravel::config();
    let limits = config.section::<ApiRateLimitConfig>();
    let (client, limit) = match owner {
        Some(Some(owner)) => (
            format!("contributor:{owner}"),
            limits.keyed_requests_per_minute,
        ),
        anonymous_or_broken => {
            // A broken key is counted against its IP, so guessing keys is limited too.
            if anonymous_or_broken.is_some() {
                request.extensions_mut().insert(BrokenApiKey);
            }
            let ip = match request.ip().to_canonical() {
                IpAddr::V6(ip) => IpAddr::V6(Ipv6Addr::from(ip.to_bits() & (u128::MAX << 64))),
                ip => ip,
            };
            (ip.to_string(), limits.requests_per_minute)
        }
    };
    Throttle::per_minute(limit.get())
        .bucket("public-api-v1")
        .by(client)
        .handle(request, next)
        .await
}

/// Answers `401` once `throttle_public_api` has counted the request.
#[middleware]
pub async fn refuse_broken_api_key(request: Request, next: Next) -> Response {
    if request.extension::<BrokenApiKey>().is_none() {
        return next.run(request).await;
    }
    (
        StatusCode::UNAUTHORIZED,
        [(WWW_AUTHENTICATE, "Bearer")],
        Json(ErrorBody {
            error: "Unauthorized".into(),
        }),
    )
        .into_response()
}

pub fn render_rate_limit(
    _: &TooManyAttempts,
    request: &Request,
    status: StatusCode,
) -> Option<Response> {
    is_public_api(request).then(|| {
        (
            status,
            Json(ErrorBody {
                error: "Too Many Requests".into(),
            }),
        )
            .into_response()
    })
}
