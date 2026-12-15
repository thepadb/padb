use laravel::auth::{Auth, Authenticated};
use laravel::db;
use laravel::hash::Password;
use laravel::http::Json;
use laravel::inertia::Page;
use laravel::model::update;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::url;
use laravel::validation::invalid;
use laravel_passkey::PasskeyAuthenticatable;
use schemars::JsonSchema;
use serde::Serialize;

use super::accounts::sign_in_page;
use super::onboarding::username_problem;
use crate::http::resources::{DEFAULT_LIMIT, RevisionPage, RevisionScope, list_revisions};
use crate::models::CURRENT_TERMS_VERSION;
use crate::models::User;
use crate::models::moderation::BANNED;

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Accounts/Settings")]
pub struct SettingsProps {
    username: Option<String>,
    passkeys: Vec<PasskeyView>,
    revisions: RevisionPage,
    creation_pending: bool,
    revision_record: Option<String>,
    revision_state: Option<String>,
}

#[laravel::query]
pub struct SettingsQuery {
    pub after: Option<String>,
    pub created: Option<String>,
    pub record_id: Option<String>,
    pub state: Option<String>,
}

struct RevisionsQuery {
    after: Option<Uuid>,
    record: Option<Uuid>,
    state: Option<String>,
}

impl TryFrom<&SettingsQuery> for RevisionsQuery {
    type Error = laravel::Error;

    fn try_from(query: &SettingsQuery) -> laravel::Result<Self> {
        let uuid = |value: Option<&str>| {
            value
                .map(Uuid::parse_str)
                .transpose()
                .map_err(|_| laravel::abort(400))
        };
        let state = query.state.clone().filter(|state| !state.is_empty());
        laravel::abort_unless(
            state
                .as_deref()
                .is_none_or(|state| matches!(state, "pending" | "accepted" | "rejected")),
            400,
        )?;
        Ok(Self {
            after: uuid(query.after.as_deref())?,
            record: uuid(query.record_id.as_deref())?,
            state,
        })
    }
}

#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct PasskeyView {
    id: String,
    name: String,
    created_at: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Rename {
    username: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ChangePassword {
    #[validate(required)]
    current_password: Password,
    #[validate(required, password)]
    password: Password,
}

pub async fn change_password(
    auth: Auth<User>,
    Valid(form): Valid<ChangePassword>,
) -> laravel::Result<Redirect> {
    if !auth.check_password(&form.current_password).await? {
        invalid!(current_password => "That isn't your current password.");
    }
    auth.update_password(&form.password).await?;
    Ok(Redirect::to("/settings"))
}

pub async fn sign_out_everywhere(
    Authenticated(user): Authenticated<User>,
    auth: Auth<User>,
) -> laravel::Result<Redirect> {
    User::query()
        .filter(User::id.eq(user.id))
        .filter(User::email.is_not_null())
        .increment(User::session_version, 1)
        .await?;
    auth.logout().await?;
    Ok(Redirect::to("/"))
}

pub async fn delete_account(
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    let session = request.session()?;
    if !signed_in_recently(
        session.get("signed_in_at"),
        laravel::now().timestamp().as_second(),
    ) {
        invalid!(reauthenticate => "You signed in over a day ago. Sign in again, then delete your account.");
    }

    // See ADR 0013 and ADR 0021.
    let public_id = user.public_id.to_string();
    let username = format!("deleted-{}", &public_id[24..]);
    db::transaction(async |_| {
        let changed = User::query()
            .filter(User::id.eq(user.id))
            .filter(User::email.is_not_null())
            .filter(User::session_version.eq(user.session_version))
            .update()
            .username(username)
            .name("")
            .email(None::<String>)
            .password(None::<laravel::hash::PasswordHash>)
            .email_verified_at(None::<laravel::time::Timestamp>)
            .remember_token(None::<laravel::auth::RememberToken>)
            .increment(User::session_version, 1)
            .await?;
        laravel::abort_unless(changed == 1, 403)?;
        laravel_passkey::Passkey::query()
            .filter(laravel_passkey::Passkey::user_id.eq(user.id))
            .delete()
            .await?;
        let sessions = &laravel::config().session;
        db::table(sessions.table.as_str())
            .filter(db::col("user_id").eq(user.id))
            .delete()
            .await?;
        Ok(())
    })
    .await?;
    session.invalidate()?;
    Ok(Redirect::to("/"))
}

pub(super) fn signed_in_recently(signed_in_at: Option<i64>, now: i64) -> bool {
    signed_in_at.is_some_and(|signed_in_at| (0..86_400).contains(&now.saturating_sub(signed_in_at)))
}

pub async fn show(
    auth: Auth<User>,
    Query(query): Query<SettingsQuery>,
) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        return Ok(
            Redirect::to(url::route(sign_in_page, [("redirect", "/settings")])?).into_response(),
        );
    };
    let passkeys = user
        .passkeys()
        .await?
        .into_iter()
        .map(|passkey| PasskeyView {
            id: passkey.id.to_string(),
            name: passkey.name,
            created_at: passkey.created_at.map(|date| date.to_string()),
        })
        .collect();
    let filters = RevisionsQuery::try_from(&query)?;
    let revisions = list_your_revisions(&user, &filters).await?;
    let page: Page = typegen::render(SettingsProps {
        username: user.username,
        passkeys,
        revisions,
        creation_pending: query.created.as_deref() == Some("pending"),
        revision_record: filters.record.map(|record| record.to_string()),
        revision_state: filters.state,
    });
    Ok(page.into_response())
}

pub async fn revisions(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<SettingsQuery>,
) -> laravel::Result<Json<RevisionPage>> {
    let filters = RevisionsQuery::try_from(&query)?;
    Ok(Json(list_your_revisions(&user, &filters).await?))
}

async fn list_your_revisions(
    user: &User,
    filters: &RevisionsQuery,
) -> laravel::Result<RevisionPage> {
    if user.is_contributor() {
        list_revisions(
            RevisionScope::Mine {
                user: user.id,
                record: filters.record,
                state: filters.state.clone(),
            },
            filters.after,
            DEFAULT_LIMIT,
        )
        .await
    } else {
        Ok(RevisionPage {
            revisions: Vec::new(),
            next: None,
        })
    }
}

pub async fn rename(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Rename>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.terms_accepted_at.is_some(), 403)?;
    if user.terms_version.as_deref() != Some(CURRENT_TERMS_VERSION) {
        invalid!(
            terms_outdated => "Accept the current contributor terms before changing your username.",
            username => "Accept the current contributor terms before changing your username."
        );
    }
    // See ADR 0013.
    if user.banned_at.is_some() {
        invalid!(username => BANNED);
    }
    let username = form.username.as_deref().unwrap_or_default().trim();
    if let Some(problem) = username_problem(username) {
        invalid!(username => problem);
    }
    let account = User::query()
        .filter(User::id.eq(user.id))
        .filter(User::email.is_not_null())
        .filter(User::banned_at.is_null())
        .filter(User::terms_version.eq(CURRENT_TERMS_VERSION));
    let changed = match update!(account { username: username }).await {
        Err(error) if laravel::db::is_unique_violation(&error) => {
            invalid!(username => "That username is taken. Choose another.");
        }
        result => result?,
    };
    laravel::abort_unless(changed == 1, 403)?;
    Ok(Redirect::to("/settings"))
}

#[cfg(test)]
mod tests {
    use super::signed_in_recently;

    #[test]
    fn recent_sign_in_requires_a_timestamp_less_than_a_day_old() {
        let now = 100_000;
        assert!(signed_in_recently(Some(now), now));
        assert!(signed_in_recently(Some(now - 86_399), now));
        assert!(!signed_in_recently(Some(now - 86_400), now));
        assert!(!signed_in_recently(Some(now + 1), now));
        assert!(!signed_in_recently(None, now));
    }
}
