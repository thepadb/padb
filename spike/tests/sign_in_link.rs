// PROTOTYPE
use app::http::handlers::sign_in_link::SignInLink;
use app::models::User;
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_sign_in_link_signs_in_once(app: Application) {
    let mail = mail::fake();
    let user = User::factory().create().await.unwrap();

    app.post("/sign-in-link").form([("email", user.email.as_str())]).await.assert_redirect_to("/check-your-email");
    let url = mail.sent::<SignInLink>().pop().unwrap().mailable().url.clone();
    let path = url.split_once("://").unwrap().1.split_once('/').map(|(_, p)| format!("/{p}")).unwrap();

    let signed_in = app.get(&path).await;
    signed_in.assert_redirect_to("/").assert_authenticated_as(&user);
    app.get("/me").with_cookies_from(&signed_in).await.assert_see(&user.email);

    // Single use: the same link again is refused.
    app.get(&path).await.assert_forbidden();
}

#[laravel::test]
async fn an_unknown_email_gets_the_same_answer_and_no_mail(app: Application) {
    let mail = mail::fake();
    app.post("/sign-in-link").form([("email", "nobody@example.com")]).await.assert_redirect_to("/check-your-email");
    mail.assert_nothing_sent();
}

#[laravel::test]
async fn a_tampered_link_is_refused(app: Application) {
    app.get("/sign-in-link/forged?expires=9999999999&signature=nope").await.assert_forbidden();
}
