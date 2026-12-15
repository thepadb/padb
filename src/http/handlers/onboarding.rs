use laravel::auth::{Auth, Authenticated};
use laravel::hash::Password;
use laravel::head::{self, Head};
use laravel::inertia::Page;
use laravel::model::update;
use laravel::prelude::*;
use laravel::url;
use laravel::validation::{InvalidInput, invalid};
use schemars::JsonSchema;
use serde::Serialize;

use super::accounts::{ReturnPath, safe_path, sign_in_page};
use crate::models::moderation::BANNED;
use crate::models::{CURRENT_TERMS_VERSION, DELETED_USERNAME_PREFIX, SYSTEM_USERNAME, User};

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Accounts/Welcome")]
#[serde(rename_all = "camelCase")]
pub struct WelcomeProps {
    onboarding_account: String,
    redirect: String,
    terms_version: &'static str,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Accounts/Terms")]
#[serde(rename_all = "camelCase")]
pub struct TermsProps {
    terms_version: &'static str,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Accounts/AcceptTerms")]
#[serde(rename_all = "camelCase")]
pub struct AcceptTermsProps {
    redirect: String,
    terms_version: &'static str,
}

#[laravel::input]
#[validate(authenticated)]
pub struct TermsAcceptance {
    terms_version: Option<String>,
    redirect: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Onboarding {
    onboarding_account: Option<String>,
    username: Option<String>,
    #[validate(required, password)]
    password: Password,
    terms: Option<String>,
    terms_version: Option<String>,
    redirect: Option<String>,
}

pub async fn welcome_page(
    Authenticated(user): Authenticated<User>,
    Query(path): Query<ReturnPath>,
) -> Response {
    let redirect = safe_path(path.redirect.as_deref());
    if user.has_completed_onboarding() {
        return Redirect::to(redirect).into_response();
    }
    typegen::render(WelcomeProps {
        onboarding_account: user.public_id.to_string(),
        redirect: redirect.to_owned(),
        terms_version: CURRENT_TERMS_VERSION,
    })
    .into_response()
}

pub async fn terms_page() -> Page {
    typegen::render(TermsProps {
        terms_version: CURRENT_TERMS_VERSION,
    })
}

pub async fn accept_terms_page(
    auth: Auth<User>,
    Query(path): Query<ReturnPath>,
    request: Request,
) -> laravel::Result<Response> {
    let redirect = safe_path(path.redirect.as_deref());
    let Some(user) = auth.user().await? else {
        let return_to = request
            .uri()
            .path_and_query()
            .map_or("/accept-terms", |path| path.as_str());
        return Ok(
            Redirect::to(url::route(sign_in_page, [("redirect", return_to)])?).into_response(),
        );
    };
    if !user.needs_terms() {
        return Ok(Redirect::to(redirect).into_response());
    }
    head::merge(Head::new().title("The contributor terms have changed"));
    let page: Page = typegen::render(AcceptTermsProps {
        redirect: redirect.to_owned(),
        terms_version: CURRENT_TERMS_VERSION,
    });
    Ok(page.into_response())
}

// See ADR 0013.
pub async fn accept_terms(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<TermsAcceptance>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.has_completed_onboarding(), 403)?;
    if form.terms_version.as_deref() != Some(CURRENT_TERMS_VERSION) {
        invalid!(terms_version => "These terms have changed. Reload the page to read the current ones.");
    }
    if user.banned_at.is_some() {
        invalid!(terms_version => BANNED);
    }
    let outstanding = User::query()
        .filter(User::id.eq(user.id))
        .filter(User::email.is_not_null())
        .filter(User::banned_at.is_null())
        .filter(User::terms_accepted_at.is_not_null())
        .filter(User::terms_version.ne(CURRENT_TERMS_VERSION));
    update!(outstanding {
        terms_version: CURRENT_TERMS_VERSION,
        terms_accepted_at: laravel::now(),
    })
    .await?;
    Ok(Redirect::to(safe_path(form.redirect.as_deref())))
}

pub async fn onboard(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Onboarding>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(!user.has_completed_onboarding(), 403)?;
    if form.onboarding_account.as_deref() != Some(user.public_id.to_string().as_str()) {
        let mut errors = InvalidInput::new();
        errors.add(
            "onboarding_account",
            "The signed-in account changed. Fill in the form again for this account.",
        );
        return Ok(Redirect::to(url::route(
            welcome_page,
            [("redirect", safe_path(form.redirect.as_deref()))],
        )?)
        .with_errors(errors));
    }
    let username = form.username.as_deref().unwrap_or_default().trim();
    let username_error = username_problem(username);
    let terms_error = if form.terms.as_deref() != Some("on") {
        Some("Accept the contributor terms to continue.")
    } else if form.terms_version.as_deref() != Some(CURRENT_TERMS_VERSION) {
        Some("The contributor terms have changed. Read and accept the current version.")
    } else {
        None
    };
    match (username_error, terms_error) {
        (Some(username), Some(terms)) => invalid!(username => username, terms => terms),
        (Some(username), None) => invalid!(username => username),
        (None, Some(terms)) => invalid!(terms => terms),
        (None, None) => {}
    }

    // See ADR 0013 and ADR 0021.
    let outstanding = User::query()
        .filter(User::id.eq(user.id))
        .filter(User::email.is_not_null())
        .filter(User::email_verified_at.is_not_null())
        .filter(
            User::terms_accepted_at.is_null() | User::username.is_null() | User::password.is_null(),
        );
    let joined = laravel::now().timestamp();
    let changed = match update!(outstanding {
        username: username,
        password: &form.password,
        terms_version: CURRENT_TERMS_VERSION,
        terms_accepted_at: joined,
        joined_at: joined,
    })
    .await
    {
        Err(error) if laravel::db::is_unique_violation(&error) => {
            invalid!(username => "That username is taken. Choose another.");
        }
        result => result?,
    };
    laravel::abort_unless(changed == 1, 403)?;
    auth.login(&User::find(user.id).await?.or_abort(403)?)
        .await?;
    Ok(Redirect::to(safe_path(form.redirect.as_deref())))
}

pub(super) fn username_problem(username: &str) -> Option<&'static str> {
    if !(3..=30).contains(&username.len()) {
        return Some("Use 3 to 30 characters.");
    }
    if !username
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    {
        return Some("Use only letters, numbers, _ and -.");
    }
    let lower = username.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        SYSTEM_USERNAME | "admin" | "moderator" | "padb"
    ) || lower.starts_with(DELETED_USERNAME_PREFIX)
    {
        return Some("That username is reserved. Choose another.");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::username_problem;

    #[test]
    fn usernames_follow_the_length_character_and_reserved_name_rules() {
        for username in ["Ab_", "abc-DEF09", &"x".repeat(30)] {
            assert_eq!(username_problem(username), None);
        }
        for username in ["ab", &"x".repeat(31)] {
            assert_eq!(username_problem(username), Some("Use 3 to 30 characters."));
        }
        for username in ["foo bar", "park!", "éclair"] {
            assert_eq!(
                username_problem(username),
                Some("Use only letters, numbers, _ and -.")
            );
        }
        for username in ["System", "ADMIN", "moderator", "paDB", "Deleted-Reader"] {
            assert_eq!(
                username_problem(username),
                Some("That username is reserved. Choose another.")
            );
        }
    }
}
