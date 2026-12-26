//! Web pages and form handlers for Events. See ADR 0025.

use laravel::auth::{Auth, Authenticated};
use laravel::head::{self, Head};
use laravel::inertia::Page;
use laravel::prelude::*;
use laravel::routing::Params;
use laravel::str::Uuid;
use laravel::url;
use laravel::validation::{Sometimes, ValidRequest, invalid};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::http::resources::event::{
    BrowseEventPage, EventResource, ParkMemberResource, browse_events, current_event, park_members,
};
use crate::http::resources::park::{BrowsePark, BrowseParkPage, browse_park};
use crate::http::resources::ride::RideParkResource;
use crate::http::resources::{
    DEFAULT_LIMIT, RevisionPage, RevisionScope, list_revisions, record_removed_at,
};
use crate::models::moderation::BANNED;
use crate::models::{
    Event, EventSave, EventSaveResult, NameHistoryEntry, Park, PartialDate, RecordType, Revision,
    RevisionState, Season, User,
};

use super::accounts::sign_in_page;
use super::not_found;
use super::onboarding::accept_terms_page;
use super::parks::{park_json, parse_entries, parse_park_id};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EventPath {
    pub event: String,
}

#[derive(Debug, Deserialize)]
pub struct ParkPath {
    park: String,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Events/Show")]
pub struct EventShowProps {
    event: EventResource,
    version: String,
    revisions: RevisionPage,
    pending_revisions: u64,
    browse_park: Option<BrowsePark>,
    browse_parks: Option<BrowseParkPage>,
    browse_events: BrowseEventPage,
    /// What the Occurrence editor picks members from.
    park_members: Vec<ParkMemberResource>,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Events/New")]
pub struct EventNewProps {
    park: RideParkResource,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Events/Removed")]
pub struct EventRemovedProps {
    id: String,
    removed_at: String,
    revisions: RevisionPage,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct CreateEvent {
    name: Option<String>,
    park: Option<String>,
    season: Option<String>,
    name_history: Sometimes<Option<Value>>,
    occurrences: Sometimes<Option<Value>>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeOccurrences {
    occurrences: Value,
    version: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeName {
    name: Option<String>,
    operation: String,
    first_used: Option<String>,
    version: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeDetails {
    park: Sometimes<Option<String>>,
    season: Option<String>,
    version: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct ChangeNameHistory {
    name_history: Value,
    version: String,
}

pub async fn show(Params(path): Params<EventPath>, auth: Auth<User>) -> laravel::Result<Page> {
    let Ok(id) = Uuid::parse_str(&path.event) else {
        return Ok(not_found::show().await);
    };
    let current = current_event(id).await?;
    let removed_at = if current.is_none() {
        record_removed_at(RecordType::Event, id).await?
    } else {
        None
    };
    if current.is_none() && removed_at.is_none() {
        return Ok(not_found::show().await);
    }
    let revisions = list_revisions(
        RevisionScope::Record(RecordType::Event, id),
        None,
        DEFAULT_LIMIT,
    )
    .await?;
    if let Some(removed_at) = removed_at {
        head::merge(Head::new().title("Event removed"));
        return Ok(typegen::render(EventRemovedProps {
            id: id.to_string(),
            removed_at,
            revisions,
        })
        .with_status(410));
    }
    let Some((event, version)) = current else {
        return Ok(not_found::show().await);
    };
    let pending_revisions = if let Some(user) = auth.user().await? {
        Revision::query()
            .filter(Revision::record_type.eq(RecordType::Event))
            .filter(Revision::record_id.eq(id))
            .filter(Revision::contributor_id.eq(user.id))
            .filter(Revision::state.eq(RevisionState::Pending))
            .count()
            .await?
    } else {
        0
    };
    let park_id = Uuid::parse_str(&event.park.id)?;
    let (browse_park, browse_parks) = browse_park(park_id)
        .await
        .map(|(park, page)| (Some(park), Some(page)))
        .map_err(laravel::report)
        .unwrap_or_default();
    let browse_events = browse_events(park_id, None).await?;
    let park_members = park_members(park_id).await?;
    head::merge(Head::new().title(event.name.clone()));
    Ok(typegen::render(EventShowProps {
        event,
        version: version.to_string(),
        revisions,
        pending_revisions,
        browse_park,
        browse_parks,
        browse_events,
        park_members,
    }))
}

pub async fn new_event(Params(path): Params<ParkPath>) -> laravel::Result<Page> {
    let Some(id) = parse_park_id(&path.park) else {
        return Ok(not_found::show().await);
    };
    let Some(park) = Park::find(id).await? else {
        return Ok(not_found::show().await);
    };
    head::merge(Head::new().title(format!("New Event at {}", park.name)));
    Ok(typegen::render(EventNewProps {
        park: RideParkResource {
            id: park.id.to_string(),
            name: park.name,
        },
    }))
}

#[laravel::http::middleware]
pub async fn require_event_contributor(
    auth: Auth<User>,
    request: Request,
    next: laravel::http::Next,
) -> laravel::Result<Response> {
    let user = auth.user().await?;
    if request.method() != laravel::http::Method::GET
        && user.as_ref().is_some_and(|user| user.banned_at.is_some())
    {
        return Ok((laravel::http::StatusCode::FORBIDDEN, BANNED).into_response());
    }
    let Some(user) = user else {
        let path = if request.method() == laravel::http::Method::GET {
            request.path()
        } else if request.path() == "/events" {
            "/parks"
        } else {
            request
                .path()
                .rsplit_once('/')
                .map_or("/parks", |(path, _)| path)
        };
        return Ok(Redirect::to(url::route(sign_in_page, [("redirect", path)])?).into_response());
    };
    if request.method() == laravel::http::Method::GET
        && user.needs_terms()
        && !request.session()?.has("errors")
    {
        let return_to = request
            .uri()
            .path_and_query()
            .map_or("/parks", |path| path.as_str());
        return Ok(
            Redirect::to(url::route(accept_terms_page, [("redirect", return_to)])?).into_response(),
        );
    }
    Ok(next.run(request).await)
}

fn season(value: Option<String>) -> laravel::Result<Season> {
    match value.and_then(|value| serde_json::from_value(Value::String(value)).ok()) {
        Some(season) => Ok(season),
        None => invalid!(season => "Choose a Season."),
    }
}

fn park(value: &str) -> laravel::Result<Uuid> {
    Uuid::parse_str(value).or_else(|_| invalid!(park => "Choose an existing Park."))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    form: ValidRequest<CreateEvent>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let name = form.name.filter(|name| !name.trim().is_empty());
    let history = park_json(&request)
        .remove("name_history")
        .or_else(|| match form.name_history {
            Sometimes::Missing => None,
            Sometimes::Present(value) => Some(value.unwrap_or_default()),
        });
    let names = match (name, history) {
        (Some(_), Some(_)) => invalid!(name => "Send either a name or a Name History."),
        (Some(name), None) => vec![NameHistoryEntry {
            name,
            first_used: None,
        }],
        (None, Some(history)) => parse_entries(history, "name_history", "name")?,
        (None, None) => invalid!(name => "Enter the Event’s name."),
    };
    let occurrences =
        park_json(&request)
            .remove("occurrences")
            .or_else(|| match form.occurrences {
                Sometimes::Missing => None,
                Sometimes::Present(value) => Some(value.unwrap_or_default()),
            });
    let edit = EventSave::Create {
        occurrences: match occurrences {
            Some(value) => parse_entries(value, "occurrences", "occurrences")?,
            None => Vec::new(),
        },
        names,
        park_id: park(form.park.as_deref().unwrap_or_default())?,
        season: season(form.season)?,
    };
    let Some(event) = saved(Event::save_revision(None, user.id, edit).await?)? else {
        return Ok(Redirect::to("/settings?created=event#your-revisions"));
    };
    Ok(Redirect::to(format!("/events/{}", event.id)))
}

pub async fn change_name(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<EventPath>,
    Valid(form): Valid<ChangeName>,
) -> laravel::Result<Redirect> {
    let Some(name) = form.name.filter(|name| !name.trim().is_empty()) else {
        invalid!(name => "Enter the Event’s name.");
    };
    let first_used = match form.first_used.as_deref().filter(|value| !value.is_empty()) {
        Some(value) => match PartialDate::parse(value) {
            Some(date) => Some(date),
            None => invalid!(first_used => "Enter a year, a month and year, or a full date."),
        },
        None => None,
    };
    let entry = NameHistoryEntry { name, first_used };
    let edit = match form.operation.as_str() {
        "rename" => EventSave::Rename(entry),
        "correct" => EventSave::CorrectName(entry),
        _ => invalid!(save => "Choose how the name changed."),
    };
    update(user.id, path, &form.version, edit).await
}

pub async fn change_details(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<EventPath>,
    Valid(form): Valid<ChangeDetails>,
) -> laravel::Result<Redirect> {
    update(
        user.id,
        path,
        &form.version,
        EventSave::Details {
            park_id: match form.park {
                Sometimes::Missing => None,
                Sometimes::Present(value) => Some(park(value.as_deref().unwrap_or_default())?),
            },
            season: season(form.season)?,
        },
    )
    .await
}

pub async fn change_name_history(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<EventPath>,
    form: ValidRequest<ChangeNameHistory>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let value = park_json(&request)
        .remove("name_history")
        .unwrap_or(form.name_history);
    let names = parse_entries(value, "name_history", "name")?;
    update(user.id, path, &form.version, EventSave::NameHistory(names)).await
}

pub async fn change_occurrences(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<EventPath>,
    form: ValidRequest<ChangeOccurrences>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let value = park_json(&request)
        .remove("occurrences")
        .unwrap_or(form.occurrences);
    let occurrences = parse_entries(value, "occurrences", "occurrences")?;
    update(
        user.id,
        path,
        &form.version,
        EventSave::Occurrences(occurrences),
    )
    .await
}

async fn update(
    user: i64,
    path: EventPath,
    version: &str,
    edit: EventSave,
) -> laravel::Result<Redirect> {
    let id = Uuid::parse_str(&path.event).map_err(|_| laravel::abort(404))?;
    let Ok(version) = version.parse() else {
        invalid!(save => "Reload the page before saving.")
    };
    saved(Event::save_revision(Some((id, version)), user, edit).await?)?;
    Ok(Redirect::to(format!("/events/{id}")))
}

fn saved(result: EventSaveResult) -> laravel::Result<Option<Event>> {
    use EventSaveResult::*;
    match result {
        Saved(event) => Ok(Some(event)),
        Pending => Ok(None),
        NotFound => Err(laravel::abort(404)),
        Stale => {
            invalid!(save => "This Event changed while you were editing. Reload the page and try again.")
        }
        Unchanged => invalid!(save => "This save changes nothing."),
        TermsOutdated => {
            invalid!(terms_outdated => "Accept the current contributor terms before saving.", save => "Accept the current contributor terms before saving.")
        }
        Banned => invalid!(save => BANNED),
        NotOnboarded => invalid!(save => "Finish setting up your account before saving."),
        UnsupportedEdit => invalid!(save => "This edit cannot be applied to the Event."),
        UnknownPark => invalid!(park => "Choose an existing Park."),
        FixedPark => invalid!(park => "An Event cannot move to another Park."),
        EmptyNameHistory => {
            invalid!(name => "An Event needs at least one Name History entry.")
        }
        BlankName(index) => {
            invalid!(name => "Enter the Event’s name.", format!("name_history[{index}].name") => "Enter the Event’s name.")
        }
        UnknownOccurrence(index) => {
            let message = "This isn’t one of this Event’s Occurrences.";
            invalid!(occurrences => message, format!("occurrences[{index}].id") => message)
        }
        MissingStart(index) => {
            let message = "Choose when the Occurrence started.";
            invalid!(occurrences => message, format!("occurrences[{index}].start") => message)
        }
        EndBeforeStart(index) => {
            let message = "An Occurrence can’t end before it starts.";
            invalid!(occurrences => message, format!("occurrences[{index}].end") => message)
        }
        RefusedMember(index, reason) => {
            let message = format!("Occurrence {}: {reason}", index + 1);
            invalid!(occurrences => message.clone(), format!("occurrences[{index}].members") => message)
        }
    }
}
