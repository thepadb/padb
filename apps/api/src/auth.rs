//! Who is calling the internal API: the user ID in a short-lived JWT from Better Auth's JWT plugin. See ADR 0013

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::{FromRef, FromRequestParts};
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use jsonwebtoken::jwk::{Jwk, JwkSet};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use serde::Deserialize;
use tokio::sync::Mutex;

use crate::error::ApiError;

/// Kept this long before being fetched again, so a key Better Auth retires stops being accepted.
const KEYS_KEPT_FOR: Duration = Duration::from_secs(60 * 60);
/// A token signed by a key not yet fetched refetches, but no more often than this, so bad tokens can't flood the website.
const REFETCH_AFTER: Duration = Duration::from_secs(30);

/// Where the keys that sign tokens come from.
#[derive(Debug, Clone)]
pub enum Keys {
    /// Fetched from Better Auth's JWKS URL, and kept
    Fetched(String),
    /// Given, as tests do
    Fixed(JwkSet),
}

/// Checks tokens' signature, expiry, issuer and audience.
#[derive(Clone)]
pub struct TokenCheck(Arc<Inner>);

struct Inner {
    keys: Keys,
    validation: Validation,
    http: reqwest::Client,
    fetched: Mutex<Option<Fetched>>,
}

struct Fetched {
    keys: JwkSet,
    at: Instant,
}

#[derive(Deserialize)]
struct Claims {
    sub: String,
}

/// Why a token was not accepted.
enum Refused {
    /// The caller's fault: answered `401`
    Token,
    /// The keys could not be fetched: answered `503`
    KeysUnavailable(String),
}

impl TokenCheck {
    pub fn new(keys: Keys, issuer: &str, audience: &str) -> Self {
        // Better Auth's JWT plugin signs with EdDSA by default; nothing else is accepted, so no token can choose a weaker algorithm
        let mut validation = Validation::new(Algorithm::EdDSA);
        validation.set_issuer(&[issuer]);
        validation.set_audience(&[audience]);
        validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
        // The website and the API share a clock
        validation.leeway = 5;
        Self(Arc::new(Inner {
            keys,
            validation,
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(5))
                .build()
                .expect("an HTTP client with only a timeout set builds"),
            fetched: Mutex::new(None),
        }))
    }

    /// The Better Auth user ID `token` was issued for.
    async fn user_id(&self, token: &str) -> Result<String, Refused> {
        let kid = decode_header(token)
            .map_err(|_| Refused::Token)?
            .kid
            .ok_or(Refused::Token)?;
        let jwk = self.key(&kid).await?.ok_or(Refused::Token)?;
        let key = DecodingKey::from_jwk(&jwk).map_err(|_| Refused::Token)?;
        let claims =
            decode::<Claims>(token, &key, &self.0.validation).map_err(|_| Refused::Token)?;
        Ok(claims.claims.sub)
    }

    /// The key `kid`, fetching the keys when they are stale or lack it.
    async fn key(&self, kid: &str) -> Result<Option<Jwk>, Refused> {
        let url = match &self.0.keys {
            Keys::Fixed(keys) => return Ok(keys.find(kid).cloned()),
            Keys::Fetched(url) => url,
        };
        // Held while fetching, so requests arriving together wait for one fetch rather than each making one
        let mut fetched = self.0.fetched.lock().await;
        let refetch = match fetched.as_ref() {
            None => true,
            Some(Fetched { keys, at }) => {
                at.elapsed() > KEYS_KEPT_FOR
                    || (keys.find(kid).is_none() && at.elapsed() > REFETCH_AFTER)
            }
        };
        if refetch {
            let keys = self.fetch(url).await.map_err(|error| {
                Refused::KeysUnavailable(format!("fetching keys from {url}: {error}"))
            })?;
            *fetched = Some(Fetched {
                keys,
                at: Instant::now(),
            });
        }
        Ok(fetched
            .as_ref()
            .and_then(|fetched| fetched.keys.find(kid).cloned()))
    }

    async fn fetch(&self, url: &str) -> Result<JwkSet, reqwest::Error> {
        self.0
            .http
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
    }
}

/// The Better Auth user calling, from a valid bearer token; any route taking it answers `401` without one.
pub struct Caller {
    pub user_id: String,
}

impl<S> FromRequestParts<S> for Caller
where
    TokenCheck: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .ok_or(ApiError::Unauthorized)?;
        match TokenCheck::from_ref(state).user_id(token).await {
            Ok(user_id) => Ok(Self { user_id }),
            Err(Refused::Token) => Err(ApiError::Unauthorized),
            Err(Refused::KeysUnavailable(error)) => Err(ApiError::Unavailable(error)),
        }
    }
}
