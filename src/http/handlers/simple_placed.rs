//! Web handlers for Park-placed kinds with no fields of their own. See ADR 0025 and ADR 0026.

macro_rules! simple_placed_handlers {
    ($Show:ident, $ShowPath:ident, $ShowShowProps:ident, $ShowNewProps:ident, $ShowRemovedProps:ident, $ShowResource:ident, $ShowSave:ident, $ShowSaveResult:ident, $BrowseShowPage:ident, $browse_shows:ident, $current_show:ident, $new_show:ident, $require_show_contributor:ident, $browse_prop:ident, $key:ident, $resource_module:ident, $sheet_page:literal, $new_page:literal, $removed_page:literal, $label:literal, $route:literal, $record_key:literal $(, $owner:ident, $owner_choices:ident, $OwnerResource:ident, $new_hotel:ident, $new_district:ident)?) => {
        use laravel::auth::Auth;
        use laravel::head::{self, Head};
        use laravel::prelude::*;
        use laravel::routing::Params;
        use laravel::str::Uuid;
        use laravel::url;
        use laravel::validation::{Sometimes, ValidRequest, invalid};
        use schemars::JsonSchema;
        use serde::{Deserialize, Serialize};
        use serde_json::Value;

        use crate::http::handlers::not_found;
        use crate::http::handlers::parks::{park_json, parse_park_id};
        use crate::http::handlers::placed::{
            ChangeName, ChangeNameHistory, ChangeStatus, ChangeStatusHistory, NewPlacement, area_change,
            load_park_areas, saved,
        };
        use crate::http::resources::destination::{BrowseContext, browse_park};
        use crate::http::resources::ride::RideParkResource;
        use crate::http::resources::$resource_module::{$BrowseShowPage, $ShowResource, $browse_shows, $current_show};
        use crate::http::resources::{
            AreaResource, DEFAULT_LIMIT, RevisionPage, RevisionScope, list_revisions, record_removed_at,
        };
        use crate::models::moderation::BANNED;
        use crate::models::{
            Park, RecordType, Revision, RevisionState, $Show, $ShowSave, $ShowSaveResult, User, save,
        };

        use super::accounts::sign_in_page;
        use super::onboarding::accept_terms_page;

        $(
            use crate::http::resources::simple_placed::$OwnerResource;
            use crate::http::handlers::parks::parse_record_id;
            use crate::models::placed::OwnerKind;
            use crate::models::{District, Hotel};
            use crate::http::handlers::placed::owner_change;
        )?

        #[derive(Debug, Deserialize, JsonSchema)]
        pub struct $ShowPath {
            pub $key: String,
        }

        #[derive(Debug, Deserialize)]
        pub struct ParkPath {
            pub park: String,
        }

        #[derive(Serialize, JsonSchema, typegen::Page)]
        #[page($sheet_page)]
        pub struct $ShowShowProps {
            pub $key: $ShowResource,
            pub areas: Vec<AreaResource>,
            pub version: String,
            pub revisions: RevisionPage,
            pub pending_revisions: u64,
            pub browse: Option<BrowseContext>,
            pub $browse_prop: $BrowseShowPage,
            $(pub $owner_choices: Vec<OwnerResource>,)?
        }

        #[derive(Serialize, JsonSchema, typegen::Page)]
        #[page($new_page)]
        pub struct $ShowNewProps {
            pub park: crate::http::resources::simple_placed::park_resource_type!(RideParkResource $(, $owner)?),
            $(pub $owner: OwnerResource,)?
            pub areas: Vec<AreaResource>,
        }

        #[derive(Serialize, JsonSchema, typegen::Page)]
        #[page($removed_page)]
        pub struct $ShowRemovedProps {
            pub id: String,
            pub removed_at: String,
            pub revisions: RevisionPage,
        }

        #[laravel::input]
        #[validate(authenticated)]
        #[serde(deny_unknown_fields)]
        pub struct CreateShow {
            park: Option<String>,
            $($owner: Option<String>,)?
            area: Option<String>,
            name: Option<String>,
            status: Option<Value>,
            began: Option<Value>,
            name_history: Sometimes<Option<Value>>,
            status_history: Sometimes<Option<Value>>,
        }

        #[laravel::input]
        #[validate(authenticated)]
        #[serde(deny_unknown_fields)]
        pub struct ChangeDetails {
            park: Sometimes<Option<String>>,
            $($owner: Sometimes<Option<String>>,)?
            area: Sometimes<Option<String>>,
            version: String,
        }

        pub async fn show(auth: Auth<User>, Params(path): Params<$ShowPath>) -> laravel::Result<Response> {
            let Ok(id) = Uuid::parse_str(&path.$key) else {
                return Ok(not_found::show().await.into_response());
            };
            let Some((show, version)) = $current_show(id).await? else {
                if let Some(removed_at) = record_removed_at(RecordType::$Show, id).await? {
                    head::merge(Head::new().title(concat!($label, " removed")));
                    return Ok(typegen::render($ShowRemovedProps {
                        id: id.to_string(),
                        removed_at,
                        revisions: list_revisions(
                            RevisionScope::Record(RecordType::$Show, id),
                            None,
                            DEFAULT_LIMIT,
                        )
                        .await?,
                    })
                    .with_status(410)
                    .into_response());
                }
                return Ok(not_found::show().await.into_response());
            };
            let park = super::simple_placed::park_ref!(show $(, $owner)?);
            let (areas, browse, $browse_shows) = if let Some(park) = park {
                let id = Uuid::parse_str(&park.id)?;
                (load_park_areas(id).await?, browse_park(id).await.map_err(laravel::report).ok(), $browse_shows(id, None).await?)
            } else {
                (Vec::new(), None, $BrowseShowPage::default())
            };
            let revisions = list_revisions(
                RevisionScope::Record(RecordType::$Show, id),
                None,
                DEFAULT_LIMIT,
            )
            .await?;
            let pending_revisions = if let Some(user) = auth.user().await? {
                Revision::query()
                    .filter(Revision::record_type.eq(RecordType::$Show))
                    .filter(Revision::record_id.eq(id))
                    .filter(Revision::contributor_id.eq(user.id))
                    .filter(Revision::state.eq(RevisionState::Pending))
                    .count()
                    .await?
            } else {
                0
            };
            $(
                let $owner_choices = if auth.user().await?.is_some_and(|user| user.has_completed_onboarding() && user.banned_at.is_none()) {
                    super::simple_placed::owner_choices().await?
                } else {
                    Vec::new()
                };
            )?
            head::merge(Head::new().title(show.name.clone()));
            Ok(typegen::render($ShowShowProps {
                $key: show,
                areas,
                version: version.to_string(),
                revisions,
                pending_revisions,
                browse,
                $browse_prop: $browse_shows,
                $($owner_choices,)?
            })
            .into_response())
        }

        pub async fn $new_show(Params(path): Params<ParkPath>) -> laravel::Result<Response> {
            let Some(park_id) = parse_park_id(&path.park) else {
                return Ok(not_found::show().await.into_response());
            };
            let Some(park) = Park::find(park_id).await? else {
                return Ok(not_found::show().await.into_response());
            };
            let areas = load_park_areas(park_id).await?;
            head::merge(Head::new().title(format!(concat!("New ", $label, " at {}"), park.name)));
            let park = RideParkResource { id: park.id.to_string(), name: park.name };
            $(let $owner = OwnerResource { kind: OwnerKind::Park, id: park.id.clone(), name: park.name.clone() };)?
            $(let park = super::simple_placed::new_park!(park, $owner);)?
            Ok(typegen::render($ShowNewProps {
                $($owner,)?
                park,
                areas,
            })
            .into_response())
        }

        $(
            #[derive(Deserialize)]
            pub struct HotelPath { pub hotel: String }

            #[derive(Deserialize)]
            pub struct DistrictPath { pub district: String }

            pub async fn $new_hotel(Params(path): Params<HotelPath>) -> laravel::Result<Response> {
                new_owned(OwnerKind::Hotel, &path.hotel).await
            }

            pub async fn $new_district(Params(path): Params<DistrictPath>) -> laravel::Result<Response> {
                new_owned(OwnerKind::District, &path.district).await
            }

            async fn new_owned(kind: OwnerKind, path: &str) -> laravel::Result<Response> {
                let Some(id) = parse_record_id(path) else {
                    return Ok(not_found::show().await.into_response());
                };
                let name = match kind {
                    OwnerKind::Hotel => Hotel::find(id).await?.map(|hotel| hotel.name),
                    OwnerKind::District => District::find(id).await?.map(|district| district.name),
                    OwnerKind::Park => None,
                };
                let Some(name) = name else {
                    return Ok(not_found::show().await.into_response());
                };
                head::merge(Head::new().title(format!(concat!("New ", $label, " at {}"), name)));
                Ok(typegen::render($ShowNewProps {
                    $owner: OwnerResource { kind, id: id.to_string(), name },
                    park: None,
                    areas: Vec::new(),
                }).into_response())
            }
        )?

        #[laravel::http::middleware]
        pub async fn $require_show_contributor(
            auth: Auth<User>,
            request: laravel::http::Request,
            next: laravel::http::Next,
        ) -> laravel::Result<Response> {
            if request.method() != laravel::http::Method::GET
                && auth
                    .user()
                    .await?
                    .is_some_and(|user| user.banned_at.is_some())
            {
                return Ok((laravel::http::StatusCode::FORBIDDEN, BANNED).into_response());
            }
            let Some(user) = auth.user().await? else {
                let path = if request.method() == laravel::http::Method::GET {
                    request.path().to_owned()
                } else if request.path() == $route {
                    "/parks".to_owned()
                } else {
                    request
                        .path()
                        .rsplit_once('/')
                        .map_or("/parks", |(path, _)| path)
                        .to_owned()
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

        pub async fn store(
            laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
            form: ValidRequest<CreateShow>,
        ) -> laravel::Result<Redirect> {
            let (form, request) = form.into_parts();
            let mut raw = park_json(&request);
            let new = super::simple_placed::new_placement!(form $(, $owner)?)?;
            let placement = new.with_histories(
                RecordType::$Show,
                &mut raw,
                form.name,
                form.name_history,
                form.status,
                form.began,
                form.status_history,
            )?;
            let edit = $ShowSave::Create(placement, ());
            let Some(show) = saved_show(save::<$Show>(None, user.id, edit).await?)? else {
                return Ok(Redirect::to(concat!("/settings?created=", $record_key, "#your-revisions")));
            };
            Ok(Redirect::to(format!(concat!($route, "/{}"), show.id)))
        }

        pub async fn change_name(
            laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
            Params(path): Params<$ShowPath>,
            form: ValidRequest<ChangeName>,
        ) -> laravel::Result<Redirect> {
            let (form, _) = form.into_parts();
            let edit = form.edit(RecordType::$Show)?;
            edit_show(user.id, &path.$key, &form.version, $ShowSave::History(edit)).await
        }

        pub async fn change_status(
            laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
            Params(path): Params<$ShowPath>,
            form: ValidRequest<ChangeStatus>,
        ) -> laravel::Result<Redirect> {
            let (form, _) = form.into_parts();
            let edit = form.edit()?;
            edit_show(user.id, &path.$key, &form.version, $ShowSave::History(edit)).await
        }

        pub async fn change_details(
            laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
            Params(path): Params<$ShowPath>,
            form: ValidRequest<ChangeDetails>,
        ) -> laravel::Result<Redirect> {
            let (form, _) = form.into_parts();
            let owner = super::simple_placed::details_owner!(RecordType::$Show, form $(, $owner)?)?;
            let area_id = area_change(form.area)?;
            edit_show(
                user.id,
                &path.$key,
                &form.version,
                $ShowSave::Details {
                    owner,
                    area_id,
                    fields: (),
                },
            )
            .await
        }

        pub async fn change_name_history(
            laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
            Params(path): Params<$ShowPath>,
            form: ValidRequest<ChangeNameHistory>,
        ) -> laravel::Result<Redirect> {
            let (form, request) = form.into_parts();
            let edit = form.edit(&request)?;
            edit_show(user.id, &path.$key, &form.version, $ShowSave::History(edit)).await
        }

        pub async fn change_status_history(
            laravel::auth::Authenticated(user): laravel::auth::Authenticated<User>,
            Params(path): Params<$ShowPath>,
            form: ValidRequest<ChangeStatusHistory>,
        ) -> laravel::Result<Redirect> {
            let (form, request) = form.into_parts();
            let edit = form.edit(&request)?;
            edit_show(user.id, &path.$key, &form.version, $ShowSave::History(edit)).await
        }

        async fn edit_show(
            user: i64,
            path: &str,
            version: &str,
            edit: $ShowSave,
        ) -> laravel::Result<Redirect> {
            let Ok(id) = Uuid::parse_str(path) else {
                return Err(laravel::abort(404));
            };
            let Ok(version) = version.parse() else {
                invalid!(save => "Reload the page before saving.");
            };
            saved_show(save::<$Show>(Some((id, version)), user, edit).await?)?;
            Ok(Redirect::to(format!(concat!($route, "/{}"), id)))
        }

        fn saved_show(result: $ShowSaveResult) -> laravel::Result<Option<$Show>> {
            saved(RecordType::$Show, result, |never| match never {})
        }
    };
}

pub(super) use simple_placed_handlers;

macro_rules! park_ref {
    ($show:ident) => {
        Some(&$show.park)
    };
    ($show:ident, $owner:ident) => {
        $show.park.as_ref()
    };
}

macro_rules! new_placement {
    ($form:ident) => {
        NewPlacement::parse($form.park, $form.area)
    };
    ($form:ident, $owner:ident) => {
        NewPlacement::owned($form.park, $form.$owner, $form.area)
    };
}

macro_rules! details_owner {
    ($kind:expr, $form:ident) => {
        crate::http::handlers::placed::park_change($kind, $form.park)
            .map(|park| park.map(crate::models::placed::OwnerChange::KeepPark))
    };
    ($kind:expr, $form:ident, $owner:ident) => {
        owner_change($kind, $form.park, $form.$owner)
    };
}

macro_rules! new_park {
    ($park:ident, $owner:ident) => {
        Some($park)
    };
}

pub(super) use {details_owner, new_park, new_placement, park_ref};

pub(super) async fn owner_choices()
-> laravel::Result<Vec<crate::http::resources::simple_placed::OwnerResource>> {
    use crate::http::resources::simple_placed::OwnerResource;
    use crate::models::placed::OwnerKind;
    use crate::models::{District, Hotel, Park};

    let mut choices = Vec::new();
    macro_rules! append {
        ($model:ident) => {
            choices.extend(
                $model::query()
                    .order_by($model::name)
                    .order_by($model::id)
                    .get()
                    .await?
                    .into_iter()
                    .map(|record| OwnerResource {
                        kind: OwnerKind::$model,
                        id: record.id.to_string(),
                        name: record.name,
                    }),
            );
        };
    }
    append!(Park);
    append!(Hotel);
    append!(District);
    Ok(choices)
}
