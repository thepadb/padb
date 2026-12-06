//! Errors every route can answer with, as `{ "error": "..." }`.

use std::error::Error;

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Debug)]
pub enum ApiError {
    /// The request was understood but its content is refused.
    Invalid(String),
    /// The request could not be read, such as a malformed query parameter.
    BadRequest(String),
    /// A request body that could not be read, answered with the status axum chose for it.
    UnreadableBody(StatusCode, String),
    /// One field of the request is refused, e.g. `username`.
    InvalidField(&'static str, String),
    /// The request clashes with what is already saved, naming the field at fault when one is.
    Conflict(Option<&'static str>, String),
    NotFound(&'static str),
    /// The record was public once but has been removed, at the given time in UTC. See ADR 0012
    Gone(&'static str, String),
    /// No valid token was sent. See ADR 0013
    Unauthorized,
    /// The caller may not do this, with why, for a client to act on.
    Forbidden(Forbidden, String),
    /// Something the API depends on could not be reached; logged, never shown.
    Unavailable(String),
    Database(sqlx::Error),
    /// Something that should never happen did, a bug in the API; logged, never shown.
    Internal(String),
}

/// What went wrong, in words meant for a person.
#[derive(Serialize, ToSchema)]
pub struct ErrorBody {
    pub error: String,
    /// The request field at fault, when it is one field, so a form can show the error beside it
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>)]
    pub field: Option<&'static str>,
    /// Why a `403` refused the request, for a client to act on
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<Forbidden>,
}

/// A record that was public once but has been removed, answered with `410` so consumers can tell a deliberate removal
/// from a broken link. See ADR 0003 and ADR 0012
#[derive(Serialize, ToSchema)]
pub struct RemovedBody {
    pub error: String,
    /// When it was removed, in UTC, e.g. `2026-12-03T10:15:00Z`
    pub removed_at: String,
}

/// Why a Contributor may not do what they asked. See ADR 0013
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Forbidden {
    /// They haven't onboarded
    NoContributor,
    /// They haven't accepted the current contributor terms
    TermsOutdated,
    /// They're banned
    Banned,
    /// Their role is too low
    NotAllowed,
    /// Nobody may Accept their own Revision
    OwnRevision,
    /// Nobody may ban, unban or change the role of themselves
    CannotTargetSelf,
    /// Only an Admin may ban or unban a Moderator or Admin
    CannotTargetRole,
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        // The underlying error, e.g. "name: A Park needs a name", without axum's "Failed to deserialize..." before it
        // axum wraps the error, so search its whole chain of sources
        let message = match std::iter::successors(rejection.source(), |error| (*error).source())
            .find_map(|error| error.downcast_ref::<serde_path_to_error::Error<serde_json::Error>>())
        {
            Some(error) => without_position(error),
            None => rejection.body_text(),
        };
        Self::UnreadableBody(rejection.status(), message)
    }
}

/// `error`'s message without serde_json's trailing " at line 1 column 27", which means nothing to a person.
fn without_position(error: &serde_path_to_error::Error<serde_json::Error>) -> String {
    let message = error.to_string();
    let json = error.inner();
    let position = format!(" at line {} column {}", json.line(), json.column());
    match message.strip_suffix(&position) {
        Some(before) => before.to_owned(),
        None => message,
    }
}

impl ApiError {
    /// What went wrong, in the words a response would give.
    pub fn into_message(self) -> String {
        self.answer().1.error
    }

    /// The status and body this error is answered with.
    pub fn answer(self) -> (StatusCode, ErrorBody) {
        let mut field = None;
        let mut code = None;
        let (status, error) = match self {
            Self::Invalid(message) => (StatusCode::UNPROCESSABLE_ENTITY, message),
            Self::BadRequest(message) => (StatusCode::BAD_REQUEST, message),
            Self::UnreadableBody(status, message) => (status, message),
            Self::InvalidField(name, message) => {
                field = Some(name);
                (StatusCode::UNPROCESSABLE_ENTITY, message)
            }
            Self::Conflict(name, message) => {
                field = name;
                (StatusCode::CONFLICT, message)
            }
            Self::NotFound(what) => (StatusCode::NOT_FOUND, format!("{what} not found")),
            Self::Gone(what, _) => (StatusCode::GONE, format!("This {what} has been removed")),
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "Sign in again: no valid token was sent".to_owned(),
            ),
            Self::Forbidden(reason, message) => {
                code = Some(reason);
                (StatusCode::FORBIDDEN, message)
            }
            Self::Unavailable(error) => {
                eprintln!("unavailable: {error}");
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Something went wrong; try again soon".to_owned(),
                )
            }
            Self::Database(error) => {
                eprintln!("database error: {error}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Something went wrong".to_owned(),
                )
            }
            Self::Internal(error) => {
                eprintln!("internal error: {error}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Something went wrong".to_owned(),
                )
            }
        };
        (status, ErrorBody { error, field, code })
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        // Answered with when, so needs a body of its own
        if let Self::Gone(_, removed_at) = &self {
            let removed_at = removed_at.clone();
            let (status, ErrorBody { error, .. }) = self.answer();
            return (status, Json(RemovedBody { error, removed_at })).into_response();
        }
        let (status, body) = self.answer();
        (status, Json(body)).into_response()
    }
}
