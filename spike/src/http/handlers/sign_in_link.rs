// PROTOTYPE: magic links. Signed + expiring URL, made single-use by a cached token. Never creates an account.
use laravel::auth::Auth;
use laravel::mail::{self, Mailable};
use laravel::prelude::*;
use laravel::{cache, str, url};

use crate::models::User;

#[derive(Mailable)]
#[mail(subject = "Your PADB sign-in link")]
pub struct SignInLink {
    pub url: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct Request {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
}

pub async fn store(form: Valid<Request>) -> laravel::Result<Redirect> {
    if let Some(user) = User::query().filter(User::email.eq(&form.email)).first().await? {
        let token: String = str::random(40);
        cache::put(&format!("sign-in-link:{token}"), user.id, 15.minutes()).await?;
        let url = url::temporary_signed_route(show, 15.minutes(), token)?;
        mail::to(&form.email).send(SignInLink { url }).await?;
    }
    // Same answer either way, so the form doesn't reveal who has an account.
    Ok(Redirect::to("/check-your-email"))
}

pub async fn show(auth: Auth<User>, Params(token): Params<String>) -> laravel::Result<Redirect> {
    let user_id: Option<u64> = cache::pull(&format!("sign-in-link:{token}")).await?;
    let user = User::find(user_id.or_abort(403)?).await?.or_abort(403)?;
    auth.login(&user).await?;
    Ok(Redirect::to("/"))
}
