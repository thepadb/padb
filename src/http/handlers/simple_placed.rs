//! Web handlers for Park-placed kinds with no fields of their own. See ADR 0025 and ADR 0026.

macro_rules! simple_placed_handlers {
    ($Show:ident, $ShowPath:ident, $ShowShowProps:ident, $ShowNewProps:ident, $ShowRemovedProps:ident, $ShowResource:ident, $ShowSave:ident, $ShowSaveResult:ident, $BrowseShowPage:ident, $browse_shows:ident, $current_show:ident, $new_show:ident, $require_show_contributor:ident, $browse_prop:ident, $key:ident, $resource_module:ident, $sheet_page:literal, $new_page:literal, $removed_page:literal, $label:literal, $route:literal, $record_key:literal) => {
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
            load_park_areas, park_change, saved,
        };
        use crate::http::resources::park::{BrowsePark, BrowseParkPage, browse_park};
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
            pub browse_park: Option<BrowsePark>,
            pub browse_parks: Option<BrowseParkPage>,
            pub $browse_prop: $BrowseShowPage,
        }

        #[derive(Serialize, JsonSchema, typegen::Page)]
        #[page($new_page)]
        pub struct $ShowNewProps {
            pub park: RideParkResource,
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
            let park_id = Uuid::parse_str(&show.park.id)?;
            let areas = load_park_areas(park_id).await?;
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
            let (browse_park, browse_parks) = browse_park(park_id)
                .await
                .map(|(park, page)| (Some(park), Some(page)))
                .map_err(laravel::report)
                .unwrap_or_default();
            let $browse_shows = $browse_shows(park_id, None).await?;
            head::merge(Head::new().title(show.name.clone()));
            Ok(typegen::render($ShowShowProps {
                $key: show,
                areas,
                version: version.to_string(),
                revisions,
                pending_revisions,
                browse_park,
                browse_parks,
                $browse_prop: $browse_shows,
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
            Ok(typegen::render($ShowNewProps {
                park: RideParkResource {
                    id: park.id.to_string(),
                    name: park.name,
                },
                areas,
            })
            .into_response())
        }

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
            let new = NewPlacement::parse(form.park, form.area)?;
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
            let park_id = park_change(RecordType::$Show, form.park)?;
            let area_id = area_change(form.area)?;
            edit_show(
                user.id,
                &path.$key,
                &form.version,
                $ShowSave::Details {
                    park_id,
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
