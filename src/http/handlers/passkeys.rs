use laravel::auth::{Auth, Authenticated};
use laravel::http::{Next, StatusCode, middleware};
use laravel::prelude::*;
use laravel_passkey::{Passkeys, http};

use super::accounts::{ReturnPath, safe_path, stamp_sign_in};
use super::settings::signed_in_recently;
use crate::models::User;

pub async fn login_options(
    Query(path): Query<ReturnPath>,
    request: Request,
) -> laravel::Result<Response> {
    request
        .session()?
        .put("url.intended", safe_path(path.redirect.as_deref()));
    http::login_options::<User>(request).await
}

pub async fn login(
    auth: Auth<User>,
    passkeys: Inject<Passkeys<User>>,
    request: Request,
) -> laravel::Result<Response> {
    let session = request.session()?.clone();
    let response = http::login(auth.clone(), passkeys, request).await?;
    if let Some(user) = auth.user().await? {
        stamp_sign_in(&user, &session);
    }
    Ok(response)
}

#[middleware]
pub async fn manage(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let Some(user) = auth.user().await? else {
        return Ok(StatusCode::UNAUTHORIZED.into_response());
    };
    if user.terms_accepted_at.is_none()
        || (request.method() != laravel::http::Method::DELETE
            && !signed_in_recently(
                request.session()?.get("signed_in_at"),
                laravel::now().timestamp().as_second(),
            ))
    {
        return Ok(StatusCode::FORBIDDEN.into_response());
    }
    Ok(next.run(request).await)
}

pub async fn remove(
    Authenticated(user): Authenticated<User>,
    passkey: laravel_passkey::Passkey,
    request: Request,
) -> laravel::Result<Response> {
    http::destroy(Authenticated(user), passkey, request).await
}
