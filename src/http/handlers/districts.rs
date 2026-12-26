//! Web handlers for Districts. See ADR 0025, ADR 0026.

use laravel::auth::{Auth, Authenticated};
use laravel::head::{self, Head};
use laravel::inertia::Page;
use laravel::prelude::*;
use laravel::routing::Params;
use laravel::validation::{Sometimes, ValidRequest, invalid};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::http::resources::district::{DistrictResource, load_district};
use crate::http::resources::simple_placed::OwnedBusinesses;
use crate::http::resources::{
    DEFAULT_LIMIT, RevisionPage, RevisionScope, list_revisions, record_removed_at,
};
use crate::models::district::{
    District, DistrictFields, DistrictSave, DistrictSaveResult, DistrictTarget, InvalidDistrictSave,
};
use crate::models::moderation::BANNED;
use crate::models::placed::{Owner, OwnerKind};
use crate::models::{
    NameHistoryEntry, PartialDate, RecordType, Resort, Revision, RevisionState, User,
};

use super::not_found;
use super::parks::{
    ChangeName, ChangeNameHistory, ChangeStatus, ChangeStatusHistory, name_field, park_json,
    parse_entries, parse_record_id, record_slug, status_entries,
};
use super::resorts::{ResortLink, ResortPath};

#[derive(Debug, Deserialize)]
pub struct DistrictPath {
    pub district: String,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Districts/New")]
pub struct DistrictNewProps {
    pub resort: ResortLink,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Districts/Show")]
pub struct DistrictShowProps {
    pub district: DistrictResource,
    pub businesses: OwnedBusinesses,
    pub resort: ResortLink,
    pub version: String,
    pub revisions: RevisionPage,
    pub pending_revisions: u64,
    pub removal_revision: Option<String>,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Districts/Removed")]
pub struct DistrictRemovedProps {
    pub id: String,
    pub removed_at: String,
    pub revisions: RevisionPage,
}

pub async fn new_district(Params(path): Params<ResortPath>) -> laravel::Result<Page> {
    let Some(id) = parse_record_id(&path.resort) else {
        return Ok(not_found::show().await);
    };
    let Some(resort) = Resort::find(id).await? else {
        return Ok(not_found::show().await);
    };
    head::merge(Head::new().title("New District"));
    Ok(typegen::render(DistrictNewProps {
        resort: ResortLink::from(resort),
    }))
}

pub async fn show(Params(path): Params<DistrictPath>, auth: Auth<User>) -> laravel::Result<Page> {
    let Some(id) = parse_record_id(&path.district) else {
        return Ok(not_found::show().await);
    };
    let scope = RevisionScope::Record(RecordType::District, id);
    let current = if let Some(district) = District::find(id).await? {
        let version = district.version.to_string();
        let resort_id = district.resort_id;
        load_district(district)
            .await?
            .map(|district| (district, version, resort_id))
    } else {
        None
    };
    let Some((district, version, resort_id)) = current else {
        if let Some(removed_at) = record_removed_at(RecordType::District, id).await? {
            head::merge(Head::new().title("District removed"));
            return Ok(typegen::render(DistrictRemovedProps {
                id: id.to_string(),
                removed_at,
                revisions: list_revisions(scope, None, DEFAULT_LIMIT).await?,
            })
            .with_status(410));
        }
        return Ok(not_found::show().await);
    };
    let viewer = auth.user().await?;
    let pending_revisions = if let Some(user) = &viewer {
        Revision::query()
            .filter(Revision::record_type.eq(RecordType::District))
            .filter(Revision::record_id.eq(id))
            .filter(Revision::contributor_id.eq(user.id))
            .filter(Revision::state.eq(RevisionState::Pending))
            .count()
            .await?
    } else {
        0
    };
    let Some(resort) = Resort::find(resort_id).await? else {
        return Ok(not_found::show().await);
    };
    let removal_revision =
        if viewer.is_some_and(|user| user.can_accept() && user.banned_at.is_none()) {
            Revision::query()
                .filter(Revision::record_type.eq(RecordType::District) & Revision::record_id.eq(id))
                .order_by(Revision::id)
                .first()
                .await?
                .filter(|revision| revision.state == RevisionState::Accepted)
                .map(|revision| revision.id.to_string())
        } else {
            None
        };
    head::merge(Head::new().title(district.name.clone()));
    Ok(typegen::render(DistrictShowProps {
        district,
        businesses: OwnedBusinesses::load(Owner {
            kind: OwnerKind::District,
            id,
        })
        .await?,
        resort: ResortLink::from(resort),
        version,
        revisions: list_revisions(scope, None, DEFAULT_LIMIT).await?,
        pending_revisions,
        removal_revision,
    }))
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct CreateDistrict {
    name: Option<String>,
    status: Option<Value>,
    began: Option<Value>,
    name_history: Sometimes<Option<Value>>,
    status_history: Sometimes<Option<Value>>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<ResortPath>,
    form: ValidRequest<CreateDistrict>,
) -> laravel::Result<Redirect> {
    let resort_id = parse_record_id(&path.resort).ok_or_else(|| laravel::abort(404))?;
    let (form, request) = form.into_parts();
    let mut raw = park_json(&request);
    let status = raw
        .remove("status")
        .or(form.status)
        .filter(|value| !value.is_null() && value.as_str() != Some(""));
    let began = raw
        .remove("began")
        .or(form.began)
        .filter(|value| !value.is_null() && value.as_str() != Some(""));
    let name = name_field(form.name);
    let mut sent = |field: &str, value: Sometimes<Option<Value>>| {
        raw.remove(field).or_else(|| match value {
            Sometimes::Missing => None,
            Sometimes::Present(value) => Some(value.unwrap_or_default()),
        })
    };
    let status_history = match (status, sent("status_history", form.status_history)) {
        (Some(_), Some(_)) => invalid!(status => "Send either a Status or a Status History."),
        (Some(status), None) => Some(json!([{ "status": status, "began": began }])),
        (None, _) if began.is_some() => {
            invalid!(status => "Choose the Status that began then, or clear the date.")
        }
        (None, history) => history,
    };
    let edit = match (
        name,
        sent("name_history", form.name_history),
        status_history,
    ) {
        (Some(name), None, None) => DistrictSave::Create { name },
        (Some(_), Some(_), _) => invalid!(name => "Send either a name or a Name History."),
        (name, history, statuses) => DistrictSave::Fields(DistrictFields {
            names: if let Some(history) = history {
                Some(parse_entries(history, "name_history", "name")?)
            } else {
                name.map(|name| {
                    vec![NameHistoryEntry {
                        name,
                        first_used: None,
                    }]
                })
            },
            statuses: statuses.map(status_entries).transpose()?,
        }),
    };
    let Some(district) =
        saved(District::save_revision(DistrictTarget::New { resort_id }, user.id, edit).await?)?
    else {
        return Ok(Redirect::to("/settings?created=district#your-revisions"));
    };
    let slug = record_slug(&district.name);
    let param = if slug.is_empty() {
        district.id.to_string()
    } else {
        format!("{}-{slug}", district.id)
    };
    Ok(Redirect::to(format!("/districts/{param}")))
}

pub async fn change_name(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<DistrictPath>,
    Valid(form): Valid<ChangeName>,
) -> laravel::Result<Redirect> {
    let Some(name) = name_field(form.name) else {
        invalid!(name => "Enter the District’s name.");
    };
    let first_used = match form.first_used.as_deref().filter(|value| !value.is_empty()) {
        Some(value) => match PartialDate::parse(value) {
            Some(date) => Some(date),
            None => invalid!(first_used => "Enter a year, a month and year, or a full date."),
        },
        None => None,
    };
    let edit = match form.operation.as_str() {
        "rename" => DistrictSave::Rename { name, first_used },
        "correct" => DistrictSave::CorrectName { name, first_used },
        _ => invalid!(save => "Choose how the name changed."),
    };
    edit_district(user.id, &path.district, &form.version, edit).await
}

pub async fn change_status(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<DistrictPath>,
    form: ValidRequest<ChangeStatus>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let mut raw = park_json(&request);
    let status = raw
        .remove("status")
        .or(form.status)
        .filter(|value| value.as_str() != Some(""));
    let began = raw.remove("began").or(form.began);
    let entry = status_entries(json!([{ "status": status, "began": began }]))?.remove(0);
    let replace = match form.operation.as_str() {
        "add" => false,
        "fix" => true,
        _ => invalid!(save => "Choose how the Status changed."),
    };
    edit_district(
        user.id,
        &path.district,
        &form.version,
        DistrictSave::ChangeStatus { entry, replace },
    )
    .await
}

pub async fn change_name_history(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<DistrictPath>,
    form: ValidRequest<ChangeNameHistory>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let value = park_json(&request)
        .remove("name_history")
        .unwrap_or(form.name_history);
    let names = parse_entries(value, "name_history", "name")?;
    edit_district(
        user.id,
        &path.district,
        &form.version,
        DistrictSave::Fields(DistrictFields {
            names: Some(names),
            ..DistrictFields::default()
        }),
    )
    .await
}

pub async fn change_status_history(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<DistrictPath>,
    form: ValidRequest<ChangeStatusHistory>,
) -> laravel::Result<Redirect> {
    let (form, request) = form.into_parts();
    let value = park_json(&request)
        .remove("status_history")
        .unwrap_or(form.status_history);
    let statuses = status_entries(value)?;
    edit_district(
        user.id,
        &path.district,
        &form.version,
        DistrictSave::Fields(DistrictFields {
            statuses: Some(statuses),
            ..DistrictFields::default()
        }),
    )
    .await
}

async fn edit_district(
    user: i64,
    path: &str,
    version: &str,
    edit: DistrictSave,
) -> laravel::Result<Redirect> {
    let Some(id) = parse_record_id(path) else {
        return Err(laravel::abort(404));
    };
    let Ok(version) = version.parse() else {
        invalid!(save => "Reload the page before saving.");
    };
    saved(District::save_revision(DistrictTarget::Existing { id, version }, user, edit).await?)?;
    Ok(Redirect::to(format!("/districts/{path}")))
}

fn saved(result: DistrictSaveResult) -> laravel::Result<Option<District>> {
    match result {
        DistrictSaveResult::Saved(district) => Ok(Some(district)),
        DistrictSaveResult::Pending => Ok(None),
        DistrictSaveResult::NotFound => Err(laravel::abort(404)),
        DistrictSaveResult::Stale => {
            invalid!(save => "This District changed while you were editing. Reload the page and try again.")
        }
        DistrictSaveResult::Unchanged => invalid!(save => "This save changes nothing."),
        DistrictSaveResult::TermsOutdated => {
            invalid!(terms_outdated => "Accept the current contributor terms before saving.", save => "Accept the current contributor terms before saving.")
        }
        DistrictSaveResult::Banned => invalid!(save => BANNED),
        DistrictSaveResult::NotOnboarded => {
            invalid!(save => "Finish setting up your account before saving.")
        }
        DistrictSaveResult::UnsupportedEdit => {
            invalid!(save => "This edit cannot be applied to the District.")
        }
        DistrictSaveResult::Invalid(error) => {
            let message = error.to_string();
            match error {
                InvalidDistrictSave::EmptyNameHistory => invalid!(name => message),
                InvalidDistrictSave::BlankName(index) => invalid!(
                    name => "Enter the District’s name.",
                    format!("name_history[{index}].name") => "Enter the District’s name."
                ),
            }
        }
    }
}
