//! Tokens as Better Auth's JWT plugin issues them: EdDSA over Ed25519, `kid` in the header, and `iat`, `exp`, `iss`, `aud` and `sub` claims. See ADR 0013

use jsonwebtoken::jwk::{Jwk, JwkSet};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode, get_current_timestamp};
use padb_api::{InternalConfig, Keys, TokenCheck};
use serde::Serialize;

pub const ISSUER: &str = "http://website.test";
pub const AUDIENCE: &str = "padb-internal-api";
pub const TERMS_VERSION: &str = "2026-12-01";
/// How far Accepted must exceed Rejected to leave review, as the API defaults to.
pub const REVIEW_THRESHOLD: i64 = 10;
pub const KEY_ID: &str = "test-key";

/// Signs tokens in tests only; the API is given its public half.
const KEY: &str = "-----BEGIN PRIVATE KEY-----
MC4CAQAwBQYDK2VwBCIEIF5oYXuE6rv0WzG/wj79UCGYXX0EHVEht0jRyLE9QsrQ
-----END PRIVATE KEY-----";

/// A key the API was never given.
const OTHER_KEY: &str = "-----BEGIN PRIVATE KEY-----
MC4CAQAwBQYDK2VwBCIEIN88f35EianikxuvPXjvaQSeq6F6+JP5ohdMblR32bh7
-----END PRIVATE KEY-----";

/// The test key's public half, as Better Auth publishes its keys at `/api/auth/jwks`.
pub fn jwks() -> JwkSet {
    let key = EncodingKey::from_ed_pem(KEY.as_bytes()).unwrap();
    let mut jwk = Jwk::from_encoding_key(&key, Algorithm::EdDSA).unwrap();
    jwk.common.key_id = Some(KEY_ID.to_owned());
    JwkSet { keys: vec![jwk] }
}

pub fn token_check(keys: Keys) -> TokenCheck {
    TokenCheck::new(keys, ISSUER, AUDIENCE)
}

pub fn config() -> InternalConfig {
    InternalConfig {
        tokens: token_check(Keys::Fixed(jwks())),
        terms_version: TERMS_VERSION.to_owned(),
        review_threshold: REVIEW_THRESHOLD,
    }
}

#[derive(Serialize)]
struct Claims<'a> {
    iat: u64,
    exp: u64,
    iss: &'a str,
    aud: &'a str,
    sub: &'a str,
}

/// A token to build, valid until changed.
pub struct Token<'a> {
    pub user: &'a str,
    pub issuer: &'a str,
    pub audience: &'a str,
    /// Seconds from now; negative has expired
    pub expires_in: i64,
    pub other_key: bool,
}

impl<'a> Token<'a> {
    pub fn for_user(user: &'a str) -> Self {
        Self {
            user,
            issuer: ISSUER,
            audience: AUDIENCE,
            // Better Auth's default lifetime
            expires_in: 15 * 60,
            other_key: false,
        }
    }

    pub fn sign(&self) -> String {
        let now = get_current_timestamp();
        let claims = Claims {
            iat: now,
            exp: now.saturating_add_signed(self.expires_in),
            iss: self.issuer,
            aud: self.audience,
            sub: self.user,
        };
        let mut header = Header::new(Algorithm::EdDSA);
        header.kid = Some(KEY_ID.to_owned());
        let pem = if self.other_key { OTHER_KEY } else { KEY };
        encode(
            &header,
            &claims,
            &EncodingKey::from_ed_pem(pem.as_bytes()).unwrap(),
        )
        .unwrap()
    }
}

/// A valid token for `user`.
pub fn token(user: &str) -> String {
    Token::for_user(user).sign()
}
