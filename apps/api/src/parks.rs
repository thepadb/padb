//! Creating, updating, listing and reading Parks.

use std::collections::HashMap;
use std::fmt;

use axum::Json;
use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Deserializer, Serialize};
use sqlx::types::Json as JsonColumn;
use sqlx::{PgConnection, PgExecutor, PgPool, Postgres, Transaction};
use utoipa::openapi::schema::{ObjectBuilder, Type};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::area::{Area, AreaSave, AreasChange, load_areas};
use crate::contributor::{ContributorId, SavingContributor};
use crate::country::Country;
use crate::error::{ApiError, ErrorBody, RemovedBody};
use crate::name_history::{NameHistory, NameHistoryEntry};
use crate::park_name::ParkName;
use crate::partial_date::{DatePrecision, PartialDate};
use crate::revision::{
    self, FieldChange, NameHistoryChange, ParkChanges, PendingRevision, RecordKey, RecordType,
    RevisionId, RevisionList, RevisionPage, RevisionState, StatusHistoryChange,
};
use crate::status_history::{Status, StatusHistoryEntry};

/// A Park's ID. See ADR 0008
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct ParkId(Uuid);

impl std::str::FromStr for ParkId {
    type Err = uuid::Error;

    fn from_str(id: &str) -> Result<Self, Self::Err> {
        Uuid::parse_str(id).map(Self)
    }
}

impl From<Uuid> for ParkId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

impl fmt::Display for ParkId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A single fixed site with attractions.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Park {
    /// UUIDv7. See ADR 0008
    #[schema(value_type = Uuid)]
    pub id: ParkId,
    /// Original Name, copied from the last entry of its Name History. See ADR 0018
    #[schema(value_type = String)]
    pub name: ParkName,
    /// ISO 3166-1 alpha-2 country code
    #[schema(value_type = String, example = "GB")]
    pub country: Country,
    /// See ADR 0009
    #[schema(schema_with = always_null)]
    pub resort: (),
    /// Every Status the Park has had, in the order saved; the last is its current Status. See ADR 0010
    pub status_history: Vec<StatusHistoryEntry>,
    /// Every name the Park has had, in the order saved; the last is its current name. See ADR 0010 and ADR 0018
    #[schema(min_items = 1)]
    pub name_history: Vec<NameHistoryEntry>,
    /// The Park's Areas, by name
    pub areas: Vec<Area>,
}

impl Park {
    /// A Park as stored; it has no Resort until Resorts exist.
    fn new(
        id: ParkId,
        name: ParkName,
        country: Country,
        histories: Histories,
        areas: Vec<Area>,
    ) -> Self {
        Self {
            id,
            name,
            country,
            resort: (),
            status_history: histories.status,
            name_history: histories.name,
            areas,
        }
    }
}

/// What a save made: the Park as it now is, or a Pending Revision when its Contributor is in review. See ADR 0013
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Saved {
    Live(Park),
    Pending(PendingRevision),
}

impl Saved {
    /// Answered with `live` and the Park when it went live, or `202` and the Revision when it is Pending.
    fn answer(self, live: StatusCode) -> Response {
        match self {
            Self::Live(park) => (live, Json(park)).into_response(),
            Self::Pending(revision) => (StatusCode::ACCEPTED, Json(revision)).into_response(),
        }
    }
}

/// A Park's lists saved whole. See ADR 0012
#[derive(Debug, Default)]
struct Histories {
    status: Vec<StatusHistoryEntry>,
    name: Vec<NameHistoryEntry>,
}

fn always_null() -> ObjectBuilder {
    ObjectBuilder::new()
        .schema_type(Type::Null)
        .description(Some(
            "The Resort this Park belongs to; always null until Resorts exist",
        ))
}

/// What a save of a new Park sends; names and countries are checked as they are read. Its name is the last entry of its Name History, never sent on its own. See ADR 0018
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewPark {
    /// ISO 3166-1 alpha-2 country code
    #[schema(value_type = String, example = "GB")]
    pub country: Country,
    /// Left out when nothing is known of it
    #[serde(default)]
    pub status_history: Vec<StatusHistoryEntry>,
    pub name_history: NameHistory,
    /// Left out when the Park has no Areas; none may have an ID yet
    #[serde(default)]
    pub areas: Vec<AreaSave>,
}

/// What a save of an existing Park sends; fields left out keep their values, and fields sent as null are refused. A rename or a corrected name is a changed Name History. See ADR 0018
#[derive(Debug, Deserialize, ToSchema)]
// A misspelt field would otherwise be dropped and the rest saved without it
#[serde(deny_unknown_fields)]
pub struct ParkUpdate {
    /// ISO 3166-1 alpha-2 country code
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = String, required = false, example = "IE")]
    pub country: Option<Country>,
    /// Replaces the whole Status History. See ADR 0012
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Vec<StatusHistoryEntry>, required = false)]
    pub status_history: Option<Vec<StatusHistoryEntry>>,
    /// Replaces the whole Name History, and so sets the name. See ADR 0012 and ADR 0018
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = NameHistory, required = false)]
    pub name_history: Option<NameHistory>,
    /// Every Area the Park keeps: those with IDs are updated, those without added, and any left out removed. See ADR 0012
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Vec<AreaSave>, required = false)]
    pub areas: Option<Vec<AreaSave>>,
}

/// Reads a field that was sent, so null is refused rather than taken as left out.
fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

/// How many Parks a page holds when no `limit` is given.
const DEFAULT_LIMIT: i64 = 50;
/// The most Parks a page may hold.
const MAX_LIMIT: i64 = 100;

/// What a list of Parks is narrowed and paged by. Read as text so a bad value gets a JSON error.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListParks {
    /// The `next` cursor from the previous page; leave out for the first page
    after: Option<String>,
    /// How many Parks to return
    // utoipa takes only literals here; a test keeps them matching MAX_LIMIT and DEFAULT_LIMIT
    #[param(value_type = Option<u32>, minimum = 1, maximum = 100, default = 50)]
    limit: Option<String>,
    /// Only Parks in this ISO 3166-1 alpha-2 country code
    #[param(example = "GB")]
    country: Option<String>,
}

/// One page of Parks, oldest first.
#[derive(Debug, Serialize, ToSchema)]
pub struct ParkPage {
    pub parks: Vec<Park>,
    /// Opaque; pass back as `after` for the next page. Null on the last page
    #[schema(required)]
    pub next: Option<String>,
}

impl ListParks {
    /// Refuses cursors, limits and countries that cannot be read, returning the Park to list after, the page size and the country.
    fn validate(self) -> Result<(Option<ParkId>, i64, Option<Country>), ApiError> {
        // A cursor is the last listed Park's ID, which orders by creation. See ADR 0008
        let after = self
            .after
            .map(|cursor| {
                Uuid::parse_str(&cursor)
                    .map(ParkId)
                    .map_err(|_| ApiError::BadRequest(format!("{cursor:?} is not a cursor")))
            })
            .transpose()?;
        let limit = match self.limit {
            None => DEFAULT_LIMIT,
            Some(limit) => limit
                .parse()
                .ok()
                .filter(|limit| (1..=MAX_LIMIT).contains(limit))
                .ok_or_else(|| {
                    ApiError::BadRequest(format!(
                        "limit must be a whole number from 1 to {MAX_LIMIT}, not {limit:?}"
                    ))
                })?,
        };
        let country = self
            .country
            .map(Country::try_from)
            .transpose()
            .map_err(ApiError::BadRequest)?;
        Ok((after, limit, country))
    }
}

/// List Parks
///
/// Pages forwards by cursor, oldest first. See ADR 0009 and ADR 0014
#[utoipa::path(
    get,
    path = "/v1/parks",
    params(ListParks),
    responses(
        (status = 200, description = "A page of Parks", body = ParkPage),
        (status = 400, description = "The cursor, limit or country cannot be read", body = ErrorBody),
    ),
)]
pub async fn list_parks(
    State(db): State<PgPool>,
    query: Result<Query<ListParks>, QueryRejection>,
) -> Result<Json<ParkPage>, ApiError> {
    let Query(query) = query.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    let (after, limit, country) = query.validate()?;
    // One more than the page holds, to learn whether another page follows
    let mut rows = sqlx::query!(
        r#"SELECT id AS "id: ParkId", name AS "name: ParkName", country AS "country: Country" FROM park
         WHERE ($1::uuid IS NULL OR id > $1) AND ($2::char(2) IS NULL OR country = $2)
         ORDER BY id
         LIMIT $3"#,
        after as _,
        country as _,
        limit + 1,
    )
    .fetch_all(&db)
    .await?;
    let next = if rows.len() as i64 > limit {
        rows.truncate(limit as usize);
        rows.last().map(|park| park.id.to_string())
    } else {
        None
    };
    let ids: Vec<ParkId> = rows.iter().map(|park| park.id).collect();
    let mut conn = db.acquire().await?;
    let mut histories = load_histories_by_park(&mut conn, &ids).await?;
    let mut areas = load_areas(&mut *conn, &ids).await?;
    let parks = rows
        .into_iter()
        .map(|park| {
            let histories = histories.remove(&park.id).unwrap_or_default();
            let areas = areas.remove(&park.id).unwrap_or_default();
            Park::new(park.id, park.name, park.country, histories, areas)
        })
        .collect();
    Ok(Json(ParkPage { parks, next }))
}

/// Get a Park
///
/// A removed Park's ID answers `410`, with when it was removed, so it's told apart from an ID never public. See ADR 0003
/// and ADR 0012
#[utoipa::path(
    get,
    path = "/v1/parks/{id}",
    params(("id" = Uuid, Path, description = "The Park's ID")),
    responses(
        (status = 200, description = "The Park", body = Park),
        (status = 404, description = "No Park has this ID", body = ErrorBody),
        (status = 410, description = "The Park has been removed", body = RemovedBody),
    ),
)]
pub async fn get_park(
    State(db): State<PgPool>,
    Path(id): Path<ParkId>,
) -> Result<Json<Park>, ApiError> {
    let mut conn = db.acquire().await?;
    if let Some(park) = load_park(&mut conn, id).await? {
        return Ok(Json(park));
    }
    Err(match removed_at(&mut conn, id).await? {
        Some(removed_at) => ApiError::Gone("Park", removed_at),
        None => ApiError::NotFound("Park"),
    })
}

/// How a Park's Revision history is paged. Read as text so a bad value gets a JSON error.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListParkRevisions {
    /// The `next` cursor from the previous page; leave out for the first page
    after: Option<String>,
    /// How many Revisions to return
    // utoipa takes only literals here; they match revision::MAX_LIMIT and revision::DEFAULT_LIMIT
    #[param(value_type = Option<u32>, minimum = 1, maximum = 100, default = 50)]
    limit: Option<String>,
}

/// List a Park's Revisions
///
/// Every save of the Park, newest first, Pending ones included, with who saved it, its state, any reason it was
/// Rejected and any fields Superseded, but not what it changed. Pages forwards by cursor, staying the same while new
/// Revisions land. A removed Park's history still answers; one erased by an Admin Delete names neither the Park nor
/// anything its Revisions held, only who erased them, when, and the Delete's public reason. See ADR 0003, ADR 0012
/// and ADR 0014
#[utoipa::path(
    get,
    path = "/v1/parks/{id}/revisions",
    params(("id" = Uuid, Path, description = "The Park's ID"), ListParkRevisions),
    responses(
        (status = 200, description = "A page of the Park's Revisions", body = RevisionPage),
        (status = 400, description = "The ID, cursor or limit cannot be read", body = ErrorBody),
        (status = 404, description = "No Park has ever been public with this ID", body = ErrorBody),
    ),
)]
pub async fn list_park_revisions(
    State(db): State<PgPool>,
    Path(id): Path<String>,
    query: Result<Query<ListParkRevisions>, QueryRejection>,
) -> Result<Json<RevisionPage>, ApiError> {
    // By hand, so a malformed ID gets a JSON error
    let id: ParkId = id
        .parse()
        .map_err(|_| ApiError::BadRequest(format!("{id:?} is not a Park ID")))?;
    let Query(query) = query.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    let after = revision::cursor(query.after)?;
    let limit = revision::limit(query.limit)?;
    if !ever_public(&db, id).await? {
        return Err(ApiError::NotFound("Park"));
    }
    let page = revision::list(
        &db,
        RevisionList::OfRecord(RecordKey {
            record_type: RecordType::Park,
            id: id.0,
        }),
        after,
        limit,
    )
    .await?;
    Ok(Json(page))
}

/// Whether the Park `id` was ever public: any of its Revisions was ever Accepted, so it exists or was removed. Not a
/// Pending creation's ID, nor one never used. See ADR 0012
async fn ever_public(db: &PgPool, id: ParkId) -> Result<bool, ApiError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (
             SELECT FROM revision
             WHERE record_type = 'park' AND record_id = $1 AND accepted_at IS NOT NULL
         ) AS "ever_public!""#,
        id as _,
    )
    .fetch_one(db)
    .await?)
}

/// When the Park `id`, which has no row, was removed, in UTC: the Rejection of its creation, as any of its Revisions was
/// ever Accepted so it was public once. None for an ID never public, such as a Pending creation's. See ADR 0012
async fn removed_at(db: &mut PgConnection, id: ParkId) -> Result<Option<String>, ApiError> {
    let found = sqlx::query!(
        r#"SELECT to_char(creation.rejected_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS rejected_at,
             EXISTS (
                 SELECT FROM revision accepted
                 WHERE accepted.record_type = 'park' AND accepted.record_id = $1 AND accepted.accepted_at IS NOT NULL
             ) AS "ever_accepted!"
         FROM revision creation
         WHERE creation.record_type = 'park' AND creation.record_id = $1
         ORDER BY creation.id
         LIMIT 1"#,
        id as _,
    )
    .fetch_optional(db)
    .await?;
    match found {
        Some(found) if found.ever_accepted => found.rejected_at.map(Some).ok_or_else(|| {
            ApiError::Internal(format!(
                "Park {id} was public but has no row, and its creation isn't Rejected"
            ))
        }),
        _ => Ok(None),
    }
}

/// Create a Park
///
/// Writes the Park, its first Revision and its Change Feed entry in one transaction. See ADR 0011 and ADR 0012
///
/// From a Contributor in review, writes only the Revision, Pending, holding the Park's ID and its Areas' IDs; the ID
/// answers `404` until the Revision is Accepted. See ADR 0013
#[utoipa::path(
    post,
    path = "/parks",
    request_body = NewPark,
    security(("bearer" = [])),
    responses(
        (status = 201, description = "The Park as saved", body = Park),
        (status = 202, description = "You're in review, so the save is a Pending Revision", body = PendingRevision),
        (status = 400, description = "The body is not JSON", body = ErrorBody),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
        (status = 403, description = "You may not save: `code` is `no_contributor`, `terms_outdated` or `banned`", body = ErrorBody),
        (status = 422, description = "The Park cannot be saved as sent", body = ErrorBody),
    ),
)]
pub async fn create_park(
    State(db): State<PgPool>,
    SavingContributor(contributor, _): SavingContributor,
    new: Result<Json<NewPark>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(new) = new?;
    Ok(save_new_park(&db, contributor, new)
        .await?
        .answer(StatusCode::CREATED))
}

/// Saves the new Park `new` as `contributor`: the Park, its first Revision and its Change Feed entry, in one
/// transaction; or only the Revision, Pending, when they're in review.
pub(crate) async fn save_new_park(
    db: &PgPool,
    contributor: ContributorId,
    new: NewPark,
) -> Result<Saved, ApiError> {
    // Assigned before anything is written, so a Pending creation holds the ID it gets once Accepted. See ADR 0008
    let id = ParkId(Uuid::now_v7());
    let changes = work_out_changes(None, new.into())?;
    let mut tx = db.begin().await?;
    let saved = save_changes(&mut tx, id, None, contributor, changes).await?;
    tx.commit().await?;
    Ok(saved)
}

/// Saves `changes` to the Park `id`, worked out against `current` (none for a new Park), as `contributor`, inside the
/// save's transaction: applied with their Revision and Change Feed entry, or kept as a Pending Revision when they're in
/// review. See ADR 0012 and ADR 0013
async fn save_changes(
    tx: &mut Transaction<'_, Postgres>,
    id: ParkId,
    current: Option<&Park>,
    contributor: ContributorId,
    changes: ParkChanges,
) -> Result<Saved, ApiError> {
    if in_review(tx, contributor).await? {
        return Ok(Saved::Pending(
            record_pending(tx, id, contributor, changes).await?,
        ));
    }
    let park = apply_changes(tx, id, current, &changes).await?;
    record_save(tx, id, contributor, changes).await?;
    Ok(Saved::Live(park))
}

/// Whether `contributor` is in review, so their saves are Pending. The system Contributor has passed. See ADR 0013
async fn in_review(
    tx: &mut Transaction<'_, Postgres>,
    contributor: ContributorId,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT review_passed_at IS NULL AS "in_review!" FROM contributor WHERE id = $1"#,
        contributor as _,
    )
    .fetch_one(&mut **tx)
    .await
}

/// Writes a live save's Revision by `contributor`, Accepted automatically (`accepted_by` null), and its Change Feed
/// entry, inside the save's transaction. See ADR 0011 and ADR 0012
async fn record_save(
    tx: &mut Transaction<'_, Postgres>,
    id: ParkId,
    contributor: ContributorId,
    changes: ParkChanges,
) -> Result<(), ApiError> {
    sqlx::query!(
        "INSERT INTO revision (record_type, record_id, contributor_id, schema_version, changes, accepted_at)
         VALUES ('park', $1, $2, $3, $4, now())",
        id as _,
        contributor as _,
        ParkChanges::SCHEMA_VERSION,
        JsonColumn(changes) as _,
    )
    .execute(&mut **tx)
    .await?;
    record_change(tx, id).await
}

/// Writes the Park `id`'s Change Feed entry, inside the transaction that changed it. See ADR 0011
async fn record_change(tx: &mut Transaction<'_, Postgres>, id: ParkId) -> Result<(), ApiError> {
    sqlx::query!(
        "INSERT INTO change (record_type, record_id) VALUES ('park', $1)",
        id as _
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Writes a save by `contributor` as a Pending Revision, inside the save's transaction: nothing else, so nothing anyone
/// else sees changes and the Change Feed has nothing new. See ADR 0011 and ADR 0012
async fn record_pending(
    tx: &mut Transaction<'_, Postgres>,
    id: ParkId,
    contributor: ContributorId,
    changes: ParkChanges,
) -> Result<PendingRevision, ApiError> {
    let revision = sqlx::query_scalar!(
        r#"INSERT INTO revision (record_type, record_id, contributor_id, schema_version, changes)
         VALUES ('park', $1, $2, $3, $4)
         RETURNING id AS "id: RevisionId""#,
        id as _,
        contributor as _,
        ParkChanges::SCHEMA_VERSION,
        JsonColumn(changes) as _,
    )
    .fetch_one(&mut **tx)
    .await?;
    Ok(PendingRevision {
        id: revision,
        state: RevisionState::Pending,
    })
}

/// Update a Park
///
/// Writes a Revision of only the changed fields and a Change Feed entry in one transaction. See ADR 0011 and ADR 0012
///
/// From a Contributor in review, writes only the Revision, Pending, worked out against the Park as it is. See ADR 0013
#[utoipa::path(
    patch,
    path = "/parks/{id}",
    params(("id" = Uuid, Path, description = "The Park's ID")),
    request_body = ParkUpdate,
    security(("bearer" = [])),
    responses(
        (status = 200, description = "The Park as saved", body = Park),
        (status = 202, description = "You're in review, so the save is a Pending Revision", body = PendingRevision),
        (status = 400, description = "The body is not JSON", body = ErrorBody),
        (status = 401, description = "No valid token was sent", body = ErrorBody),
        (status = 403, description = "You may not save: `code` is `no_contributor`, `terms_outdated` or `banned`", body = ErrorBody),
        (status = 404, description = "No Park has this ID, or its creation is still Pending", body = ErrorBody),
        (status = 422, description = "The save cannot be made as sent, or changes nothing", body = ErrorBody),
    ),
)]
pub async fn update_park(
    State(db): State<PgPool>,
    SavingContributor(contributor, _): SavingContributor,
    Path(id): Path<ParkId>,
    update: Result<Json<ParkUpdate>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(update) = update?;
    Ok(save_park_update(&db, contributor, id, update)
        .await?
        .answer(StatusCode::OK))
}

/// Saves `update` to the Park `id` as `contributor`: a Revision of only the changed fields and a Change Feed entry, in
/// one transaction; or only the Revision, Pending, when they're in review.
pub(crate) async fn save_park_update(
    db: &PgPool,
    contributor: ContributorId,
    id: ParkId,
    update: ParkUpdate,
) -> Result<Saved, ApiError> {
    let mut tx = db.begin().await?;
    // A Pending creation has no row, so is not found
    let current = lock_park(&mut tx, id)
        .await?
        .ok_or(ApiError::NotFound("Park"))?;
    let changes = work_out_changes(Some(&current), update)?;
    let saved = save_changes(&mut tx, id, Some(&current), contributor, changes).await?;
    tx.commit().await?;
    Ok(saved)
}

/// Applies the Pending Revision `revision`'s `changes` to the Park `id`, inside the Accept's transaction, which holds the
/// Revision's row: the Park's row is held too, so no save or other Accept changes it meanwhile. A `creation` makes the
/// Park with the IDs it holds. Any field changed since the Revision was made is skipped; returns their names, as
/// `superseded_fields` stores them. Writes a Change Feed entry when anything was applied. See ADR 0011 and ADR 0012
///
/// Refused with `409` when the Park has since been removed.
pub(crate) async fn accept_changes(
    tx: &mut Transaction<'_, Postgres>,
    revision: RevisionId,
    id: ParkId,
    creation: bool,
    mut changes: ParkChanges,
) -> Result<Vec<String>, ApiError> {
    let current = lock_park(tx, id).await?;
    let Some(current) = current else {
        if !creation {
            return Err(ApiError::Conflict(
                None,
                "This Park has been removed since, so the Revision can't be applied. Reject it instead.".to_owned(),
            ));
        }
        apply_changes(tx, id, None, &changes).await?;
        record_change(tx, id).await?;
        return Ok(Vec::new());
    };
    let superseded = superseded_fields(tx, revision, id, &current, &changes).await?;
    changes.leave_out(&superseded);
    if !changes.is_empty() {
        apply_changes(tx, id, Some(&current), &changes).await?;
        record_change(tx, id).await?;
    }
    Ok(superseded)
}

/// Sets the fields of the Park `id` that the Accepted Revision `revision` applied back to their values before it, inside
/// the Rejection's transaction, which holds the Revision's row: the Park's row is held too, so no save or Accept changes
/// it meanwhile. `changes` are the Revision's, and `superseded` the fields it skipped when Accepted, so never applied.
/// Any field changed since is left as it is; returns their names, in the order of `changes`. Writes no Revision, and a
/// Change Feed entry when anything was set back. See ADR 0011 and ADR 0012
///
/// Refused with `409` when the Park has since been removed.
pub(crate) async fn reject_changes(
    tx: &mut Transaction<'_, Postgres>,
    revision: RevisionId,
    id: ParkId,
    changes: &ParkChanges,
    superseded: &[String],
) -> Result<Vec<String>, ApiError> {
    let current = lock_park(tx, id).await?.ok_or_else(|| {
        ApiError::Conflict(
            None,
            "This Park has been removed since, so there's nothing to set back.".to_owned(),
        )
    })?;
    let (undo, kept) = undo_changes(tx, revision, &current, changes, superseded).await?;
    if !undo.is_empty() {
        apply_changes(tx, id, Some(&current), &undo).await?;
        record_change(tx, id).await?;
    }
    Ok(kept)
}

/// Removes the Park `id`, with its histories and Areas, inside `remover`'s Rejection of its Accepted creation, Rejects
/// its Pending Revisions as `remover`, with no reason, and writes a Change Feed entry. Its Revisions stay, so its ID answers
/// `410` from then on. See ADR 0011 and ADR 0012
///
/// Refused with `409` when the Park has been removed already.
pub(crate) async fn remove_park(
    tx: &mut Transaction<'_, Postgres>,
    id: ParkId,
    remover: ContributorId,
) -> Result<(), ApiError> {
    // Its Pending Revisions before its row, as an Accept takes them, so a concurrent Accept waits rather than deadlocks
    sqlx::query!(
        "SELECT FROM revision WHERE record_type = 'park' AND record_id = $1 AND state = 'pending' ORDER BY id FOR UPDATE",
        id as _,
    )
    .execute(&mut **tx)
    .await?;
    // Histories and Areas go with it, by ON DELETE CASCADE
    let removed = sqlx::query!("DELETE FROM park WHERE id = $1", id as _)
        .execute(&mut **tx)
        .await?;
    if removed.rows_affected() == 0 {
        return Err(ApiError::Conflict(
            None,
            "This Park has been removed already.".to_owned(),
        ));
    }
    // See ADR 0012
    sqlx::query!(
        "UPDATE revision SET rejected_by = $2, rejected_at = clock_timestamp(), rejected_with_record = true
         WHERE record_type = 'park' AND record_id = $1 AND state = 'pending'",
        id as _,
        remover as _,
    )
    .execute(&mut **tx)
    .await?;
    record_change(tx, id).await
}

/// How Rejecting the Accepted Revision `revision`, whose `changes` skipped `superseded` when Accepted, would set the Park
/// as it is now (`current`) back: the changes that undo what it applied, worked out against `current`, and the fields
/// it would leave as they are, as changed since, named as `superseded_fields` stores them, in the order of `changes`. A
/// field counts as changed since when it's no longer as the Revision left it, or a later Revision changed it. Exact
/// inside a transaction holding the Park's row. See ADR 0012
pub(crate) async fn undo_changes(
    db: &mut PgConnection,
    revision: RevisionId,
    current: &Park,
    changes: &ParkChanges,
    superseded: &[String],
) -> Result<(ParkChanges, Vec<String>), sqlx::Error> {
    let since = fields_changed_since(db, revision, current.id).await?;
    // Superseded fields were never applied, so have nothing to undo or keep
    let applied = |field: &str| !superseded.iter().any(|skipped| skipped == field);
    let untouched = |field: &str| applied(field) && !since.iter().any(|changed| changed == field);
    // Each field's undoing, when it's still as the Revision left it and nothing changed it since
    let name = changes
        .name
        .as_ref()
        .filter(|change| change.to.as_ref() == Some(&current.name) && untouched("name"))
        .map(FieldChange::reversed);
    let country = changes
        .country
        .as_ref()
        .filter(|change| change.to.as_ref() == Some(&current.country) && untouched("country"))
        .map(FieldChange::reversed);
    let status_history = changes
        .status_history
        .as_ref()
        .filter(|_| untouched("status_history"))
        .and_then(|change| change.reverted_from(&current.status_history))
        .and_then(|before| StatusHistoryChange::between(&current.status_history, &before));
    let name_history = changes
        .name_history
        .as_ref()
        .filter(|_| untouched("name_history"))
        .and_then(|change| change.reverted_from(&current.name_history))
        .and_then(|before| NameHistoryChange::between(&current.name_history, &before));
    let areas = changes
        .areas
        .as_ref()
        .filter(|_| untouched("areas"))
        .map(AreasChange::reversed)
        .filter(|undo| undo.fits(&current.areas));
    // The name is copied from the last entry of the Name History, so the two go together. See ADR 0018
    let names_undone = (changes.name.is_none() || !applied("name") || name.is_some())
        && (changes.name_history.is_none() || !applied("name_history") || name_history.is_some());
    let (name, name_history) = if names_undone {
        (name, name_history)
    } else {
        (None, None)
    };
    let undo = ParkChanges {
        name,
        country,
        status_history,
        name_history,
        areas,
    };

    let mut kept = Vec::new();
    macro_rules! kept {
        ($($field:ident),*) => {$(
            if changes.$field.is_some() && applied(stringify!($field)) && undo.$field.is_none() {
                kept.push(stringify!($field).to_owned());
            }
        )*};
    }
    kept!(name, country, status_history, name_history, areas);
    Ok((undo, kept))
}

/// Which of `changes`, the Pending Revision `revision`'s to the Park `id` as it is now (`current`), Accepting would skip
/// as Superseded: what it changed from no longer fits, or a later Revision changed it. Named as `superseded_fields`
/// stores them, in the order of `changes`. See ADR 0012
pub(crate) async fn superseded_fields(
    db: &mut PgConnection,
    revision: RevisionId,
    id: ParkId,
    current: &Park,
    changes: &ParkChanges,
) -> Result<Vec<String>, sqlx::Error> {
    let since = fields_changed_since(db, revision, id).await?;
    // Each field is named once, as the key `fields_changed_since` reads from `changes`
    macro_rules! superseded {
        ($field:ident, |$change:ident| $fits:expr) => {
            changes.$field.as_ref().is_some_and(|$change| {
                !$fits || since.iter().any(|changed| changed == stringify!($field))
            })
        };
    }
    let name = superseded!(name, |change| change.from.as_ref() == Some(&current.name));
    let country = superseded!(country, |change| change.from.as_ref()
        == Some(&current.country));
    let status_history = superseded!(status_history, |change| change
        .applied_to(&current.status_history)
        .is_some());
    let name_history = superseded!(name_history, |change| change
        .applied_to(&current.name_history)
        .is_some());
    let areas = superseded!(areas, |change| change.fits(&current.areas));
    // The name is copied from the last entry of the Name History, so the two go together. See ADR 0018
    let names = name || name_history;

    let mut superseded = Vec::new();
    macro_rules! list {
        ($($field:ident if $skipped:expr),*) => {$(
            if $skipped && changes.$field.is_some() {
                superseded.push(stringify!($field).to_owned());
            }
        )*};
    }
    list!(name if names, country if country, status_history if status_history, name_history if names, areas if areas);
    Ok(superseded)
}

/// The fields of the Park `id` that a Revision changed after `revision` was made, applied when saved or since Accepted,
/// or set back by a Rejection since; fields a Rejection left as they were aren't. Exact inside a transaction holding the
/// Park's row. See ADR 0012
async fn fields_changed_since(
    db: &mut PgConnection,
    revision: RevisionId,
    id: ParkId,
) -> Result<Vec<String>, sqlx::Error> {
    // Saves, live and Pending, write their Revisions holding the Park's row, so their IDs are in the order they were
    // made (ADR 0008). An Accept or Rejection lands later than its Revision was made, so goes by when it did, against
    // when `revision` was written; any landing in the same millisecond counts as since
    sqlx::query_scalar!(
        r#"SELECT DISTINCT field AS "field!"
         FROM revision made, revision later, jsonb_object_keys(later.changes) AS field
         WHERE made.id = $1
             AND later.record_type = 'park' AND later.record_id = $2 AND later.id <> made.id
             AND later.accepted_at IS NOT NULL
             AND NOT field = ANY(later.superseded_fields)
             AND ((later.accepted_by IS NULL AND later.id > made.id)
                 OR (later.accepted_by IS NOT NULL AND later.accepted_at >= uuid_extract_timestamp(made.id))
                 OR (later.rejected_at >= uuid_extract_timestamp(made.id) AND NOT field = ANY(later.kept_fields)))"#,
        revision as _,
        id as _,
    )
    .fetch_all(db)
    .await
}

impl From<NewPark> for ParkUpdate {
    /// A new Park as a save of every field.
    fn from(new: NewPark) -> Self {
        Self {
            country: Some(new.country),
            status_history: Some(new.status_history),
            name_history: Some(new.name_history),
            areas: Some(new.areas),
        }
    }
}

/// How `save` changes the Park `current`, or makes a new Park when there is none; refused if it changes nothing. Nothing is written. See ADR 0012
fn work_out_changes(current: Option<&Park>, save: ParkUpdate) -> Result<ParkChanges, ApiError> {
    let ParkUpdate {
        country,
        status_history,
        name_history,
        areas,
    } = save;
    // See ADR 0018
    let (name, name_history) = name_history.map(NameHistory::into_parts).unzip();
    let changes = ParkChanges {
        name: FieldChange::sent(current.map(|park| &park.name), name),
        country: FieldChange::sent(current.map(|park| &park.country), country),
        status_history: status_history.and_then(|history| {
            StatusHistoryChange::between(current.map_or(&[], |park| &park.status_history), &history)
        }),
        name_history: name_history.and_then(|history| {
            NameHistoryChange::between(current.map_or(&[], |park| &park.name_history), &history)
        }),
        areas: areas
            .map(|areas| AreasChange::between(current.map_or(&[], |park| &park.areas), areas))
            .transpose()?
            .flatten(),
    };
    if changes.is_empty() {
        return Err(ApiError::Invalid("This save changes nothing".to_owned()));
    }
    Ok(changes)
}

/// Writes `changes` to the Park `id`, as they were worked out against `current` (none for a new Park), inside the save's transaction; returns the Park as it now is. See ADR 0012
async fn apply_changes(
    tx: &mut Transaction<'_, Postgres>,
    id: ParkId,
    current: Option<&Park>,
    changes: &ParkChanges,
) -> Result<Park, ApiError> {
    let name = FieldChange::value_after(&changes.name, current.map(|park| &park.name));
    let country = FieldChange::value_after(&changes.country, current.map(|park| &park.country));
    // Never met by a save, which checks both are sent; a stored Revision applied later could be damaged
    let (Some(name), Some(country)) = (name, country) else {
        return Err(ApiError::Internal(format!(
            "changes to Park {id} leave it without a name or a country"
        )));
    };
    match current {
        Some(_) => {
            sqlx::query!(
                "UPDATE park SET name = $2, country = $3, updated_at = now() WHERE id = $1",
                id as _,
                &name as _,
                &country as _,
            )
            .execute(&mut **tx)
            .await?;
        }
        None => {
            sqlx::query!(
                "INSERT INTO park (id, name, country) VALUES ($1, $2, $3)",
                id as _,
                &name as _,
                &country as _,
            )
            .execute(&mut **tx)
            .await?;
        }
    }
    // Never unfit for a save, which works the change out against `current`; Accept checks first
    let unfit = |list| ApiError::Internal(format!("changes to Park {id}'s {list} don't fit it"));
    if let Some(change) = &changes.status_history {
        let history = change
            .applied_to(current.map_or(&[], |park| &park.status_history))
            .ok_or_else(|| unfit("Status History"))?;
        replace_status_history(tx, id, &history).await?;
    }
    if let Some(change) = &changes.name_history {
        let history = change
            .applied_to(current.map_or(&[], |park| &park.name_history))
            .ok_or_else(|| unfit("Name History"))?;
        replace_name_history(tx, id, &history).await?;
    }
    if let Some(change) = &changes.areas {
        change.apply(tx, id).await?;
    }
    // Read back, so Areas are in the order they are listed
    Ok(load_park(tx, id).await?.expect("written above"))
}

/// A Park's own row, before its histories and Areas are read.
struct ParkRow {
    id: ParkId,
    name: ParkName,
    country: Country,
}

/// The Parks `ids`, by ID; IDs no Park has are left out.
pub(crate) async fn load_parks(
    db: &mut PgConnection,
    ids: &[ParkId],
) -> Result<HashMap<ParkId, Park>, sqlx::Error> {
    let rows = sqlx::query_as!(
        ParkRow,
        r#"SELECT id AS "id: ParkId", name AS "name: ParkName", country AS "country: Country"
         FROM park WHERE id = ANY($1)"#,
        ids as _
    )
    .fetch_all(&mut *db)
    .await?;
    let found: Vec<ParkId> = rows.iter().map(|park| park.id).collect();
    let mut histories = load_histories_by_park(db, &found).await?;
    let mut areas = load_areas(&mut *db, &found).await?;
    Ok(rows
        .into_iter()
        .map(|park| {
            let histories = histories.remove(&park.id).unwrap_or_default();
            let areas = areas.remove(&park.id).unwrap_or_default();
            (
                park.id,
                Park::new(park.id, park.name, park.country, histories, areas),
            )
        })
        .collect())
}

/// The Park `id`, or none if no Park has it.
async fn load_park(db: &mut PgConnection, id: ParkId) -> Result<Option<Park>, sqlx::Error> {
    let park = sqlx::query_as!(
        ParkRow,
        r#"SELECT id AS "id: ParkId", name AS "name: ParkName", country AS "country: Country"
         FROM park WHERE id = $1"#,
        id as _
    )
    .fetch_optional(&mut *db)
    .await?;
    complete_park(db, park).await
}

/// The Park `id`, its row held `FOR UPDATE` until the save's transaction ends so a concurrent save cannot change the values this Revision records as `from`; none if no Park has it.
async fn lock_park(
    tx: &mut Transaction<'_, Postgres>,
    id: ParkId,
) -> Result<Option<Park>, sqlx::Error> {
    let park = sqlx::query_as!(
        ParkRow,
        r#"SELECT id AS "id: ParkId", name AS "name: ParkName", country AS "country: Country"
         FROM park WHERE id = $1 FOR UPDATE"#,
        id as _
    )
    .fetch_optional(&mut **tx)
    .await?;
    complete_park(tx, park).await
}

/// `park` with its histories and Areas read in.
async fn complete_park(
    db: &mut PgConnection,
    park: Option<ParkRow>,
) -> Result<Option<Park>, sqlx::Error> {
    let Some(park) = park else {
        return Ok(None);
    };
    let id = park.id;
    let histories = load_park_histories(db, id).await?;
    let areas = load_park_areas(db, id).await?;
    Ok(Some(Park::new(
        park.id,
        park.name,
        park.country,
        histories,
        areas,
    )))
}

/// The Status Histories of the Parks `ids`, each in order; Parks with none are left out.
async fn load_status_histories(
    db: impl PgExecutor<'_>,
    ids: &[ParkId],
) -> Result<HashMap<ParkId, Vec<StatusHistoryEntry>>, sqlx::Error> {
    let ids: Vec<Uuid> = ids.iter().map(|id| id.0).collect();
    let rows = sqlx::query!(
        r#"SELECT park_id AS "park_id: ParkId", status AS "status: Status",
             to_char(began_on, 'YYYY-MM-DD') AS began_on,
             began_precision AS "began_precision: DatePrecision"
         FROM park_status_history WHERE park_id = ANY($1)
         ORDER BY park_id, position"#,
        &ids,
    )
    .fetch_all(db)
    .await?;
    let mut histories: HashMap<ParkId, Vec<StatusHistoryEntry>> = HashMap::new();
    for row in rows {
        let began = PartialDate::read_stored(row.began_on, row.began_precision)?;
        histories
            .entry(row.park_id)
            .or_default()
            .push(StatusHistoryEntry {
                status: row.status,
                began,
            });
    }
    Ok(histories)
}

/// The histories of the Parks `ids`; Parks with none are left out.
async fn load_histories_by_park(
    db: &mut PgConnection,
    ids: &[ParkId],
) -> Result<HashMap<ParkId, Histories>, sqlx::Error> {
    let statuses = load_status_histories(&mut *db, ids).await?;
    let names = load_name_histories(&mut *db, ids).await?;
    let mut histories: HashMap<ParkId, Histories> = HashMap::new();
    for (id, status) in statuses {
        histories.entry(id).or_default().status = status;
    }
    for (id, name) in names {
        histories.entry(id).or_default().name = name;
    }
    Ok(histories)
}

/// The histories of the Park `id`, each in order.
async fn load_park_histories(db: &mut PgConnection, id: ParkId) -> Result<Histories, sqlx::Error> {
    Ok(load_histories_by_park(db, &[id])
        .await?
        .remove(&id)
        .unwrap_or_default())
}

/// The Areas of the Park `id`, by name.
async fn load_park_areas(db: &mut PgConnection, id: ParkId) -> Result<Vec<Area>, sqlx::Error> {
    Ok(load_areas(db, &[id]).await?.remove(&id).unwrap_or_default())
}

/// The Name Histories of the Parks `ids`, each in order; Parks with none are left out.
async fn load_name_histories(
    db: impl PgExecutor<'_>,
    ids: &[ParkId],
) -> Result<HashMap<ParkId, Vec<NameHistoryEntry>>, sqlx::Error> {
    let ids: Vec<Uuid> = ids.iter().map(|id| id.0).collect();
    let rows = sqlx::query!(
        r#"SELECT park_id AS "park_id: ParkId", name AS "name: ParkName",
             to_char(first_used_on, 'YYYY-MM-DD') AS first_used_on,
             first_used_precision AS "first_used_precision: DatePrecision"
         FROM park_name_history WHERE park_id = ANY($1)
         ORDER BY park_id, position"#,
        &ids,
    )
    .fetch_all(db)
    .await?;
    let mut histories: HashMap<ParkId, Vec<NameHistoryEntry>> = HashMap::new();
    for row in rows {
        let first_used = PartialDate::read_stored(row.first_used_on, row.first_used_precision)?;
        histories
            .entry(row.park_id)
            .or_default()
            .push(NameHistoryEntry {
                name: row.name,
                first_used,
            });
    }
    Ok(histories)
}

/// Replaces the Park `id`'s Status History with `entries`, numbered by position, inside the save's transaction. See ADR 0012
async fn replace_status_history(
    tx: &mut Transaction<'_, Postgres>,
    id: ParkId,
    entries: &[StatusHistoryEntry],
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM park_status_history WHERE park_id = $1",
        id as _
    )
    .execute(&mut **tx)
    .await?;
    for (position, entry) in (0_i32..).zip(entries) {
        let (began_on, began_precision) = entry.began.map(PartialDate::stored).unzip();
        sqlx::query!(
            "INSERT INTO park_status_history (park_id, position, status, began_on, began_precision)
             VALUES ($1, $2, $3, $4::text::date, $5)",
            id as _,
            position,
            entry.status as _,
            began_on,
            began_precision as _,
        )
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

/// Replaces the Park `id`'s Name History with `entries`, numbered by position, inside the save's transaction. See ADR 0012
async fn replace_name_history(
    tx: &mut Transaction<'_, Postgres>,
    id: ParkId,
    entries: &[NameHistoryEntry],
) -> Result<(), sqlx::Error> {
    sqlx::query!("DELETE FROM park_name_history WHERE park_id = $1", id as _)
        .execute(&mut **tx)
        .await?;
    for (position, entry) in (0_i32..).zip(entries) {
        let (first_used_on, first_used_precision) =
            entry.first_used.map(PartialDate::stored).unzip();
        sqlx::query!(
            "INSERT INTO park_name_history (park_id, position, name, first_used_on, first_used_precision)
             VALUES ($1, $2, $3, $4::text::date, $5)",
            id as _,
            position,
            &entry.name as _,
            first_used_on,
            first_used_precision as _,
        )
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}
