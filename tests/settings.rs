use app::models::User;
use laravel::hash::Password;
use laravel::model::create;
use laravel::str;
use laravel::testing::prelude::*;

const PASSWORD: &str = "a long password";

async fn reader(email: &str, username: &str, version: &str) -> laravel::Result<User> {
    create!(User {
        public_id: str::uuid7(),
        name: "",
        email: email,
        email_verified_at: laravel::now(),
        password: Password::from(PASSWORD),
        username: username,
        terms_accepted_at: laravel::now(),
        terms_version: version,
    })
    .await
}

#[laravel::test]
async fn rename_validates_names_and_keeps_the_chosen_case(app: Application) -> laravel::Result<()> {
    let user = reader("reader@example.com", "Reader", "2026-12-01").await?;
    reader("other@example.com", "Other", "2026-12-01").await?;
    for (username, message) in [
        ("ab", "Use 3 to 30 characters."),
        ("deleted-a", "That username is reserved. Choose another."),
        ("other", "That username is taken. Choose another."),
    ] {
        app.post("/settings/username")
            .acting_as(&user)
            .json(serde_json::json!({ "username": username }))
            .await
            .assert_unprocessable()
            .assert_json_path("errors.username.0", message);
    }
    for username in ["reader", "NewReader"] {
        app.post("/settings/username")
            .acting_as(&user)
            .form([("username", username)])
            .await
            .assert_redirect_to("/settings");
        assert_eq!(
            User::find(user.id).await?.unwrap().username.as_deref(),
            Some(username)
        );
    }
    Ok(())
}

#[laravel::test]
async fn settings_requires_sign_in_and_returns_to_settings(
    app: Application,
) -> laravel::Result<()> {
    app.get("/settings")
        .await
        .assert_redirect_to("/sign-in?redirect=%2Fsettings");

    reader("reader@example.com", "Reader", "2026-12-01").await?;
    let signed_in = app
        .post("/sign-in")
        .form([
            ("email", "reader@example.com"),
            ("password", "a long password"),
            ("redirect", "/settings"),
        ])
        .await;
    signed_in.assert_redirect_to("/settings");
    app.get("/settings")
        .with_cookies_from(&signed_in)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Accounts/Settings");
    Ok(())
}

#[laravel::test]
async fn renaming_requires_an_onboarded_contributor_on_current_terms(
    app: Application,
) -> laravel::Result<()> {
    app.post("/settings/username")
        .json(serde_json::json!({ "username": "NewReader" }))
        .await
        .assert_status(401);
    let user = reader("reader@example.com", "Reader", "2026-01-01").await?;
    app.post("/settings/username")
        .acting_as(&user)
        .json(serde_json::json!({ "username": "NewReader" }))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "errors.username.0",
            "Accept the current contributor terms before changing your username.",
        );
    let user = create!(User {
        public_id: str::uuid7(),
        name: "",
        email: "new@example.com",
        email_verified_at: laravel::now(),
    })
    .await?;
    app.post("/settings/username")
        .acting_as(&user)
        .form([("username", "NewReader")])
        .await
        .assert_redirect_to("/welcome?redirect=%2Fsettings%2Fusername");
    Ok(())
}

#[laravel::test]
async fn passkey_registration_requires_completed_onboarding(
    app: Application,
) -> laravel::Result<()> {
    let user = create!(User {
        public_id: str::uuid7(),
        name: "",
        email: "unfinished@example.com",
        email_verified_at: laravel::now(),
        username: "Unfinished",
        terms_accepted_at: laravel::now(),
        terms_version: "2026-12-01",
    })
    .await?;
    app.get("/user/passkeys/options")
        .acting_as(&user)
        .with_session(serde_json::json!({ "signed_in_at": laravel::now().timestamp().as_second() }))
        .await
        .assert_status(403);
    Ok(())
}

#[laravel::test]
async fn sign_out_everywhere_revokes_two_sessions(app: Application) -> laravel::Result<()> {
    reader("reader@example.com", "Reader", "2026-12-01").await?;
    let login = [("email", "reader@example.com"), ("password", PASSWORD)];
    let first = app.post("/sign-in").form(login).await;
    let second = app.post("/sign-in").form(login).await;
    app.post("/settings/sign-out-everywhere")
        .with_cookies_from(&first)
        .await
        .assert_redirect_to("/");
    for session in [&first, &second] {
        app.get("/settings")
            .with_cookies_from(session)
            .await
            .assert_redirect_to("/sign-in?redirect=%2Fsettings");
    }
    Ok(())
}

#[laravel::test]
async fn deleting_a_stale_session_is_refused_then_fresh_sign_in_can_delete(
    app: Application,
) -> laravel::Result<()> {
    let user = reader("reader@example.com", "Reader", "2026-12-01").await?;
    let other = reader("other@example.com", "Other", "2026-12-01").await?;
    let login = [("email", "reader@example.com"), ("password", PASSWORD)];
    let first = app.post("/sign-in").form(login).await;
    let second = app.post("/sign-in").form(login).await;
    let passkey = create!(laravel_passkey::Passkey {
        user_id: user.id,
        name: "Security key",
        credential_id: "settings-test-key",
        credential: serde_json::json!({}),
    })
    .await?;
    app.post("/account/delete")
        .acting_as(&user)
        .with_session(
            serde_json::json!({ "signed_in_at": laravel::now().timestamp().as_second() - 86_400 }),
        )
        .json(serde_json::json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "errors.reauthenticate.0",
            "You signed in over a day ago. Sign in again, then delete your account.",
        );
    app.post("/account/delete")
        .with_cookies_from(&first)
        .await
        .assert_redirect_to("/");
    app.post("/account/delete")
        .with_cookies_from(&first)
        .json(serde_json::json!({}))
        .await
        .assert_status(401);
    let deleted = User::find(user.id).await?.unwrap();
    assert!(laravel_passkey::Passkey::find(passkey.id).await?.is_none());
    let public_id = user.public_id.to_string();
    assert_eq!(
        deleted.username.unwrap(),
        format!("deleted-{}", &public_id[24..])
    );
    assert!(
        deleted.email.is_none()
            && deleted.password.is_none()
            && deleted.email_verified_at.is_none()
    );
    assert_eq!(
        User::find(other.id).await?.unwrap().username.as_deref(),
        Some("Other")
    );
    app.get("/settings")
        .with_cookies_from(&second)
        .await
        .assert_redirect_to("/sign-in?redirect=%2Fsettings");
    app.post("/sign-in")
        .json(serde_json::json!({ "email": "reader@example.com", "password": PASSWORD }))
        .await
        .assert_unprocessable();
    Ok(())
}
