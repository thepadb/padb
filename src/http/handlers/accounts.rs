use laravel::auth::{Auth, Passwords};
use laravel::hash::Password;
use laravel::inertia::{Inertia, Page};
use laravel::mail::{self, Message};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::session::Session;
use laravel::validation::{ValidRequest, invalid};
use laravel::{cache, db, str, url};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::models::User;

const SIGNED_IN_AT: &str = "signed_in_at";

pub struct AccountsConfig {
    pub signups_open: bool,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Accounts/SignUp")]
#[serde(rename_all = "camelCase")]
pub struct SignUpProps {
    pub signups_open: bool,
}

pub async fn sign_up_page() -> Page {
    typegen::render(SignUpProps {
        signups_open: laravel::config().section::<AccountsConfig>().signups_open,
    })
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Accounts/SignIn")]
pub struct SignInProps {
    pub redirect: String,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Accounts/SignInLink")]
pub struct SignInLinkProps {
    pub redirect: String,
    pub expired: bool,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Accounts/CheckYourEmail")]
pub struct CheckYourEmailProps {}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Accounts/ForgotPassword")]
pub struct ForgotPasswordProps {
    expired: bool,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Accounts/ResetPassword")]
pub struct ResetPasswordProps {
    pub email: String,
    pub token: String,
}

#[derive(Serialize, JsonSchema, typegen::Page)]
#[page("Accounts/ConfirmAccountSwitch")]
#[serde(rename_all = "camelCase")]
pub struct ConfirmAccountSwitchProps {
    action: String,
    current_email: String,
    target_email: String,
    confirmed_account: String,
}

#[laravel::query]
pub struct ReturnPath {
    pub(super) redirect: Option<String>,
}

#[laravel::query]
pub struct SignInLinkQuery {
    redirect: Option<String>,
    #[default]
    expired: bool,
}

#[laravel::query]
pub struct ForgotPasswordQuery {
    #[default]
    expired: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct SignUp {
    #[transform(lowercase)]
    #[validate(required, email, max_length(254))]
    email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email, max_length(254))]
    email: String,
    #[validate(required)]
    password: Password,
    redirect: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct EmailLink {
    #[transform(lowercase)]
    #[validate(required, email, max_length(254))]
    email: String,
    redirect: Option<String>,
}

#[laravel::query]
pub struct ResetAddress {
    #[default]
    email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required, email, max_length(254))]
    email: String,
    #[validate(required)]
    token: String,
    #[validate(required, password)]
    password: Password,
}

#[laravel::input]
#[validate(anyone)]
pub struct ConfirmAccountSwitch {
    #[validate(required)]
    confirmed_account: String,
}

#[derive(Serialize, Deserialize)]
struct Verification {
    user_id: i64,
    email: String,
    #[serde(default)]
    redirect: String,
}

#[derive(Serialize, Deserialize)]
struct SignInLink {
    user_id: i64,
    redirect: String,
}

pub async fn sign_up(request: Request) -> laravel::Result<Redirect> {
    laravel::abort_unless(
        laravel::config().section::<AccountsConfig>().signups_open,
        403,
    )?;
    rate_limit::attempt(&format!("sign-up:{}", request.ip()), Limit::per_minute(10)).await??;
    let form: SignUp = request.validate().await?;
    let user = User::first_or_create(
        User::email.eq(&form.email),
        create!(User {
            public_id: str::uuid7(),
            name: "",
            ..
        }),
    )
    .await?;
    if user.email_verified_at.is_none() {
        send_verification(&user, "/").await?;
    }
    Ok(Redirect::to("/check-your-email"))
}

#[laravel::auth::page(login)]
pub async fn sign_in_page(Query(path): Query<ReturnPath>) -> Page {
    typegen::render(SignInProps {
        redirect: safe_path(path.redirect.as_deref()).to_owned(),
    })
}

pub async fn check_your_email() -> Page {
    typegen::render(CheckYourEmailProps {})
}

pub async fn sign_in_link_page(Query(query): Query<SignInLinkQuery>) -> Page {
    typegen::render(SignInLinkProps {
        redirect: safe_path(query.redirect.as_deref()).to_owned(),
        expired: query.expired,
    })
}

pub async fn request_sign_in_link(form: ValidRequest<EmailLink>) -> laravel::Result<Redirect> {
    rate_limit::attempt(
        &format!("magic-ip:{}", form.request().ip()),
        Limit::per_minute(5),
    )
    .await??;
    if let Some(user) = User::query()
        .filter(User::email.eq(&form.email))
        .filter(User::email_verified_at.is_not_null())
        .first()
        .await?
        && allow_email(&format!("magic-mail:{}", user.id), 5).await?
    {
        let token: String = str::random(40);
        let lifetime = 5.minutes();
        cache::put(
            &link_key("magic-token", &token),
            SignInLink {
                user_id: user.id,
                redirect: safe_path(form.redirect.as_deref()).into(),
            },
            lifetime,
        )
        .await?;
        let link = url::temporary_signed_route(consume_sign_in_link, lifetime, &token)?;
        mail::to(&form.email)
            .send_background(Message::new().subject("Sign in to PADB").text(format!(
                "Open this link to sign in to PADB:\n\n{link}\n\nIt works once, within 5 minutes. If you didn't ask to sign in, ignore this email."
            )))?;
    }
    Ok(Redirect::to("/check-your-email"))
}

pub async fn consume_sign_in_link(
    auth: Auth<User>,
    Params(token): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    let key = link_key("magic-token", &token);
    let Some(user) = magic_link_user(&key, &request).await? else {
        return Ok(expired_sign_in_link().into_response());
    };
    if let Some(current) = other_account(&auth, &user).await? {
        return Ok(confirm_account_switch(&request, &current, &user)?.into_response());
    }
    Ok(finish_magic_link(&key, &auth, &user, &request)
        .await?
        .into_response())
}

pub async fn confirm_sign_in_link(
    auth: Auth<User>,
    inertia: Inertia,
    Params(token): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    let key = link_key("magic-token", &token);
    let Some(user) = magic_link_user(&key, &request).await? else {
        return Ok(expired_sign_in_link());
    };
    let form: ConfirmAccountSwitch = request.validate().await?;
    let current = other_account(&auth, &user).await?.or_abort(403)?;
    laravel::abort_unless(current.public_id.to_string() == form.confirmed_account, 403)?;
    let redirect = finish_magic_link(&key, &auth, &user, &request).await?;
    inertia.clear_history();
    Ok(redirect)
}

async fn magic_link_user(key: &str, request: &Request) -> laravel::Result<Option<User>> {
    if !request.has_valid_signature() {
        return Ok(None);
    }
    let Some(link) = cache::get::<SignInLink>(key).await? else {
        return Ok(None);
    };
    let user = User::find(link.user_id).await?.or_abort(403)?;
    laravel::abort_unless(user.email_verified_at.is_some(), 403)?;
    Ok(Some(user))
}

async fn finish_magic_link(
    key: &str,
    auth: &Auth<User>,
    user: &User,
    request: &Request,
) -> laravel::Result<Redirect> {
    let Some(link) = take_link::<SignInLink>(key).await? else {
        return Ok(expired_sign_in_link());
    };
    finish_sign_in(auth, user, request).await?;
    Ok(Redirect::to(safe_path(Some(&link.redirect))))
}

fn expired_sign_in_link() -> Redirect {
    Redirect::to("/sign-in-link?expired=true")
}

pub async fn forgot_password_page(Query(query): Query<ForgotPasswordQuery>) -> Page {
    typegen::render(ForgotPasswordProps {
        expired: query.expired,
    })
}

pub async fn request_password_reset(
    passwords: Passwords<User>,
    form: ValidRequest<EmailLink>,
) -> laravel::Result<Redirect> {
    rate_limit::attempt(
        &format!("reset-ip:{}", form.request().ip()),
        Limit::per_minute(5),
    )
    .await??;
    if let Some(user) = User::query()
        .filter(User::email.eq(&form.email))
        .first()
        .await?
    {
        cache::lock(&format!("reset-password:{}", user.id), 30.seconds())?
            .get(async || {
                let key = format!("reset-mail:{}", user.id);
                let (now, mut sent) = recent_mail(&key).await?;
                if sent.len() < 3 {
                    passwords.send_reset_link_with(&form.email, async |_, token| {
                        let link = url::route(reset_password_page, [("token", token.as_str()), ("email", form.email.as_str())])?;
                        mail::to(&form.email).send_background(Message::new().subject("Reset your PADB password").text(format!(
                            "Open this link to choose a new password for PADB:\n\n{link}\n\nIt works once, within an hour. If you didn't ask to reset your password, ignore this email."
                        )))?;
                        sent.push(now);
                        cache::put(&key, sent, 1.hours()).await
                    }).await?;
                }
                Ok(())
            }).await?;
    }
    Ok(Redirect::to("/check-your-email"))
}

#[laravel::auth::page(reset_password)]
pub async fn reset_password_page(
    passwords: Passwords<User>,
    Params(token): Params<String>,
    Query(ResetAddress { email }): Query<ResetAddress>,
) -> laravel::Result<Response> {
    if passwords.validate(&email, &token).await?.is_none() {
        return Ok(expired_reset_link().into_response());
    }
    Ok(typegen::render(ResetPasswordProps { email, token }).into_response())
}

fn expired_reset_link() -> Redirect {
    Redirect::to("/forgot-password?expired=true")
}

pub async fn reset_password(
    passwords: Passwords<User>,
    Valid(form): Valid<ResetPassword>,
) -> laravel::Result<Redirect> {
    let Some(user) = passwords.validate(&form.email, &form.token).await? else {
        return Ok(expired_reset_link());
    };
    let changed = cache::lock(&format!("reset-password:{}", user.id), 30.seconds())?
        .get(async || {
            if passwords
                .validate(&form.email, &form.token)
                .await?
                .is_none()
            {
                return Ok(false);
            }
            passwords
                .reset(&form.email, &form.token, &form.password)
                .await?;
            Ok(true)
        })
        .await?;
    Ok(if changed == Some(true) {
        Redirect::to("/sign-in")
    } else {
        expired_reset_link()
    })
}

pub async fn sign_in(auth: Auth<User>, form: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let key = format!("sign-in:{}|{}", form.email, form.request().ip());
    let limit = Limit::per_minute(5);
    rate_limit::check(&key, limit).await??;
    let user = db::transaction(async |_| {
        // The guard may rehash the password. Do not let it overwrite a concurrent password change.
        User::query()
            .filter(User::email.eq(&form.email))
            .lock_for_update()
            .first()
            .await?;
        auth.validate(&form.email, &form.password).await
    })
    .await?;
    let Some(user) = user else {
        rate_limit::hit(&key, limit).await?;
        invalid!(email => "The email or password is wrong.");
    };
    if user.email_verified_at.is_none() {
        send_verification(&user, safe_path(form.redirect.as_deref())).await?;
        invalid!(email => "Check your email to finish setting up your account.");
    }
    if !user.has_completed_onboarding() {
        invalid!(email => "Use a sign-in link to finish setting up your account.");
    }
    rate_limit::clear(&key).await?;
    finish_sign_in(&auth, &user, form.request()).await?;
    Ok(Redirect::to(safe_path(form.redirect.as_deref())))
}

pub async fn verify_email(
    auth: Auth<User>,
    Params(token): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    let key = link_key("verify-email", &token);
    // A used link may have been opened by a mail scanner, so point the recipient at signing in
    let Some((_, user)) = pending_verification(&key).await? else {
        return Ok(expired_sign_in_link().into_response());
    };
    let current = auth.user().await?;
    if let Some(current) = current.as_ref().filter(|current| current.id != user.id) {
        return Ok(confirm_account_switch(&request, current, &user)?.into_response());
    }
    Ok(
        finish_verification(&key, &auth, &request, current.as_ref(), None)
            .await?
            .into_response(),
    )
}

pub async fn confirm_verify_email(
    auth: Auth<User>,
    inertia: Inertia,
    Params(token): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    let form: ConfirmAccountSwitch = request.validate().await?;
    let current = auth.user().await?.or_abort(403)?;
    let redirect = finish_verification(
        &link_key("verify-email", &token),
        &auth,
        &request,
        Some(&current),
        Some(&form.confirmed_account),
    )
    .await?;
    inertia.clear_history();
    Ok(redirect)
}

async fn finish_verification(
    key: &str,
    auth: &Auth<User>,
    request: &Request,
    current: Option<&User>,
    confirmed_account: Option<&str>,
) -> laravel::Result<Redirect> {
    let (user, redirect) = cache::lock(&format!("consume:{key}"), 30.seconds())?
        .get(async || {
            db::transaction(async |_| {
                let (verification, user) = pending_verification(key).await?.or_abort(403)?;
                let expected_account = current
                    .filter(|current| current.id != user.id)
                    .map(|current| current.public_id.to_string());
                laravel::abort_unless(confirmed_account == expected_account.as_deref(), 403)?;
                let query = User::query()
                    .filter(User::id.eq(verification.user_id))
                    .filter(User::email.eq(&verification.email))
                    .filter(User::email_verified_at.is_null());
                let verified = update!(query {
                    email_verified_at: laravel::now(),
                })
                .await?;
                laravel::abort_unless(verified == 1, 403)?;
                cache::forget(key).await?;
                Ok((
                    User::find(user.id).await?.or_abort(403)?,
                    verification.redirect,
                ))
            })
            .await
        })
        .await?
        .or_abort(403)?;
    finish_sign_in(auth, &user, request).await?;
    Ok(Redirect::to(safe_path(Some(&redirect))))
}

async fn other_account(auth: &Auth<User>, user: &User) -> laravel::Result<Option<User>> {
    Ok(auth.user().await?.filter(|current| current.id != user.id))
}

fn confirm_account_switch(
    request: &Request,
    current: &User,
    target: &User,
) -> laravel::Result<Page> {
    Ok(typegen::render(ConfirmAccountSwitchProps {
        action: link_action(request),
        current_email: current.email.clone().or_abort(403)?,
        target_email: target.email.clone().or_abort(403)?,
        confirmed_account: current.public_id.to_string(),
    }))
}

async fn pending_verification(key: &str) -> laravel::Result<Option<(Verification, User)>> {
    let Some(verification) = cache::get::<Verification>(key).await? else {
        return Ok(None);
    };
    let query = User::query()
        .filter(User::id.eq(verification.user_id))
        .filter(User::email.eq(&verification.email))
        .filter(User::email_verified_at.is_null());
    Ok(query.first().await?.map(|user| (verification, user)))
}

fn link_action(request: &Request) -> String {
    request.uri().path_and_query().map_or_else(
        || request.path().to_owned(),
        |path| path.as_str().to_owned(),
    )
}

pub async fn sign_out(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();
    Ok(Redirect::to("/"))
}

async fn send_verification(user: &User, redirect: &str) -> laravel::Result<()> {
    let Some(email) = &user.email else {
        return Ok(());
    };
    let limit =
        rate_limit::attempt(&format!("verify-email:{}", user.id), Limit::per_hour(5)).await?;
    if limit.is_ok() {
        let token: String = str::random(40);
        let lifetime = 1.hours();
        let link = url::temporary_signed_route(verify_email, lifetime, &token)?;
        cache::put(
            &link_key("verify-email", &token),
            Verification {
                user_id: user.id,
                email: email.clone(),
                redirect: redirect.to_owned(),
            },
            lifetime,
        )
        .await?;
        mail::to(email)
            .send_background(Message::new().subject("Verify your email for PADB").text(format!(
                "Open this link to verify your email address and sign in to PADB:\n\n{link}\n\nIf you didn't sign up, ignore this email."
            )))?;
    }
    Ok(())
}

fn link_key(namespace: &str, token: &str) -> String {
    let hash = hex::encode(Sha256::digest(token.as_bytes()));
    format!("{namespace}:{hash}")
}

async fn take_link<T: serde::de::DeserializeOwned + Send>(key: &str) -> laravel::Result<Option<T>> {
    // Cache pull reads and deletes separately, so two link requests must not run it together.
    let value = cache::lock(&format!("consume:{key}"), 30.seconds())?
        .get(async || cache::pull(key).await)
        .await?;
    Ok(value.flatten())
}

async fn allow_email(key: &str, max: usize) -> laravel::Result<bool> {
    let allowed = cache::lock(&format!("quota:{key}"), 30.seconds())?
        .get(async || {
            let (now, mut sent) = recent_mail(key).await?;
            if sent.len() >= max {
                return Ok(false);
            }
            sent.push(now);
            cache::put(key, sent, 1.hours()).await?;
            Ok(true)
        })
        .await?;
    Ok(allowed.unwrap_or(false))
}

async fn recent_mail(key: &str) -> laravel::Result<(i64, Vec<i64>)> {
    let now = laravel::now().timestamp().as_second();
    let mut sent = cache::get::<Vec<i64>>(key).await?.unwrap_or_default();
    sent.retain(|time| now - time < 3600);
    Ok((now, sent))
}

async fn finish_sign_in(auth: &Auth<User>, user: &User, request: &Request) -> laravel::Result<()> {
    auth.login(user).await?;
    stamp_sign_in(user, request.session()?);
    Ok(())
}

pub(super) fn stamp_sign_in(user: &User, session: &Session) {
    session.put(SIGNED_IN_AT, laravel::now().timestamp().as_second());
    session.put(
        crate::http::middleware::SESSION_VERSION,
        user.session_version,
    );
    // Laravel Rust 0.2 reads this key when associating database sessions with their user.
    session.put("_auth.web.id", user.id);
}

pub(super) fn signed_in_recently(session: &Session) -> bool {
    sign_in_is_recent(
        session.get(SIGNED_IN_AT),
        laravel::now().timestamp().as_second(),
    )
}

pub(super) fn sign_in_is_recent(signed_in_at: Option<i64>, now: i64) -> bool {
    signed_in_at.is_some_and(|signed_in_at| (0..86_400).contains(&now.saturating_sub(signed_in_at)))
}

pub(super) fn safe_path(path: Option<&str>) -> &str {
    path.filter(|path| {
        path.starts_with('/')
            && !path.starts_with("//")
            && !path.contains('\\')
            && !path.chars().any(char::is_control)
    })
    .unwrap_or("/")
}

#[cfg(test)]
mod tests {
    use super::safe_path;

    #[test]
    fn return_paths_keep_queries_but_stay_on_this_site() {
        assert_eq!(
            safe_path(Some("/parks?country=GB-ENG")),
            "/parks?country=GB-ENG"
        );
        for path in [
            "https://example.com",
            "//example.com",
            "/\\example.com",
            "/\n/example.com",
        ] {
            assert_eq!(safe_path(Some(path)), "/");
        }
    }
}
