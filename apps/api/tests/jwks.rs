//! The API fetches the website's published keys (JWKS) to check tokens, and keeps them rather than fetching per request. See ADR 0013

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use common::get_json_as;
use common::tokens::{self, token};
use padb_api::{InternalConfig, Keys};
use sqlx::PgPool;
use tokio::net::TcpListener;

/// Serves `tokens::jwks()` as Better Auth does, returning its URL and how many times it has been fetched.
async fn serve_jwks() -> (String, Arc<AtomicUsize>) {
    let fetches = Arc::new(AtomicUsize::new(0));
    let counter = fetches.clone();
    let app = Router::new().route(
        "/api/auth/jwks",
        get(move || {
            counter.fetch_add(1, Ordering::SeqCst);
            async { Json(tokens::jwks()) }
        }),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{address}/api/auth/jwks"), fetches)
}

fn router_fetching_from(db: &PgPool, url: &str) -> (Router, InternalConfig) {
    let config = InternalConfig {
        tokens: tokens::token_check(Keys::Fetched(url.to_owned())),
        terms_version: tokens::TERMS_VERSION.to_owned(),
        review_threshold: tokens::REVIEW_THRESHOLD,
    };
    (
        padb_api::internal_router(db.clone(), config.clone()),
        config,
    )
}

#[sqlx::test]
async fn keys_are_fetched_once_and_kept(db: PgPool) {
    let (url, fetches) = serve_jwks().await;
    let (router, _) = router_fetching_from(&db, &url);
    for _ in 0..3 {
        let (status, body) =
            get_json_as(router.clone(), "/contributors/me", Some(&token("user-1"))).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    }
    assert_eq!(fetches.load(Ordering::SeqCst), 1);
}

#[sqlx::test]
async fn unfetchable_keys_make_the_api_unavailable(db: PgPool) {
    // Nothing listens here, so checking a token cannot be done, which is the API's fault rather than the caller's
    let (router, _) = router_fetching_from(&db, "http://127.0.0.1:9/api/auth/jwks");
    let (status, body) = get_json_as(router, "/contributors/me", Some(&token("user-1"))).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
}
