//! Public API handlers for Park-placed kinds with no fields of their own. See ADR 0014, ADR 0020 and ADR 0025.

macro_rules! simple_placed_api {
    ($Show:ident, $ShowPath:ident, $ListShowsQuery:ident, $ShowRemoved:ident, $ShowPageResource:ident, $ShowResource:ident, $current_show:ident, $list_shows:ident, $resource_module:ident, $key:ident, $label:literal) => {
        use laravel::axum::extract::{Query as RawQuery, rejection::QueryRejection};
        use laravel::http::{Json, StatusCode};
        use laravel::prelude::*;
        use laravel::routing::Params;
        use laravel::str::Uuid;
        use schemars::JsonSchema;
        use serde::{Deserialize, Serialize};

        use crate::http::resources::$resource_module::{
            $ShowPageResource, $ShowResource, $current_show, $list_shows,
        };
        use crate::http::resources::{
            DEFAULT_LIMIT, RevisionPage, RevisionScope, list_revisions, record_removed_at,
        };
        use crate::models::RecordType;

        use super::{ApiResult, RevisionQuery, bad_request, not_found, paging, revision_paging};

        #[derive(Debug, Deserialize, JsonSchema)]
        pub struct $ListShowsQuery {
            /// Cursor from the previous page's `next` field.
            pub after: Option<String>,
            /// Maximum number of records to return (1 to 100, default 50).
            #[schemars(
                with = "Option<u64>",
                range(min = 1, max = 100),
                default = "default_limit"
            )]
            pub limit: Option<String>,
            /// Return only records at this Park (UUID).
            pub park: Option<String>,
        }

        const fn default_limit() -> Option<u64> {
            Some(DEFAULT_LIMIT)
        }

        #[derive(Debug, Deserialize, JsonSchema)]
        pub struct $ShowPath {
            /// UUIDv7 identifier.
            pub $key: String,
        }

        /// Body returned with 410 Gone when the record was removed.
        #[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
        pub struct $ShowRemoved {
            /// Human-readable message explaining that the record was removed.
            pub error: String,
            /// RFC 3339 timestamp when the record was removed.
            pub removed_at: String,
        }

        pub async fn index(
            query: Result<RawQuery<$ListShowsQuery>, QueryRejection>,
        ) -> laravel::Result<ApiResult<$ShowPageResource>> {
            let RawQuery(query) = match query {
                Ok(query) => query,
                Err(error) => return Ok(Err(bad_request(error.body_text()))),
            };
            let (after, limit) = match paging(query.after, query.limit) {
                Ok(paging) => paging,
                Err(error) => return Ok(Err(error)),
            };
            let park = match query.park {
                Some(raw) => match Uuid::parse_str(&raw) {
                    Ok(id) => Some(id),
                    Err(_) => return Ok(Err(bad_request(format!("{raw:?} is not a Park ID")))),
                },
                None => None,
            };
            Ok(Ok(Json($list_shows(after, limit, park).await?)))
        }

        pub async fn show(Params(path): Params<$ShowPath>) -> laravel::Result<Response> {
            let Ok(id) = Uuid::parse_str(&path.$key) else {
                return Ok(bad_request(format!(
                    concat!("{:?} is not a ", $label, " ID"),
                    path.$key
                ))
                .into_response());
            };
            if let Some((show, _)) = $current_show(id).await? {
                return Ok(Json(show).into_response());
            }
            if let Some(removed_at) = record_removed_at(RecordType::$Show, id).await? {
                return Ok((
                    StatusCode::GONE,
                    Json($ShowRemoved {
                        error: concat!("This ", $label, " was removed.").into(),
                        removed_at,
                    }),
                )
                    .into_response());
            }
            Ok(not_found(concat!($label, " not found")).into_response())
        }

        pub async fn revisions(
            Params(path): Params<$ShowPath>,
            query: Result<RawQuery<RevisionQuery>, QueryRejection>,
        ) -> laravel::Result<ApiResult<RevisionPage>> {
            let Ok(id) = Uuid::parse_str(&path.$key) else {
                return Ok(Err(bad_request(format!(
                    concat!("{:?} is not a ", $label, " ID"),
                    path.$key
                ))));
            };
            let (after, limit) = match revision_paging(query) {
                Ok(paging) => paging,
                Err(error) => return Ok(Err(error)),
            };
            if $current_show(id).await?.is_none()
                && record_removed_at(RecordType::$Show, id).await?.is_none()
            {
                return Ok(Err(not_found(concat!($label, " not found"))));
            }
            Ok(Ok(Json(
                list_revisions(RevisionScope::Record(RecordType::$Show, id), after, limit).await?,
            )))
        }

        #[allow(dead_code)]
        const _: Option<$ShowResource> = None;
    };
}

pub(super) use simple_placed_api;
