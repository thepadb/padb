use std::net::{IpAddr, Ipv6Addr};
use std::num::NonZeroU32;

use laravel::http::middleware::Throttle;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::rate_limit::TooManyAttempts;

use crate::http::resources::ErrorBody;

pub struct ApiRateLimitConfig {
    pub requests_per_minute: NonZeroU32,
}

fn is_public_api(request: &Request) -> bool {
    let path = request.path();
    path == "/api/v1" || path.starts_with("/api/v1/")
}

// See ADR 0020.
#[middleware]
pub async fn throttle_public_api(request: Request, next: Next) -> laravel::Result<Response> {
    if !is_public_api(&request) {
        return Ok(next.run(request).await);
    }

    let ip = match request.ip().to_canonical() {
        IpAddr::V6(ip) => IpAddr::V6(Ipv6Addr::from(ip.to_bits() & (u128::MAX << 64))),
        ip => ip,
    };
    let limit = laravel::config()
        .section::<ApiRateLimitConfig>()
        .requests_per_minute;
    Throttle::per_minute(limit.get())
        .bucket("public-api-v1")
        .by(ip.to_string())
        .handle(request, next)
        .await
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
