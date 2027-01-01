use app::models::User;
use laravel::mail::{self, Message};
use laravel::model::create;
use laravel::str;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

fn open_sign_ups() -> Application {
    app::testing::configure()
        .with_env("SIGNUPS_OPEN", "true")
        .create()
}

fn disabled_sign_ups() -> Application {
    app::testing::configure()
        .with_env("SIGNUPS_OPEN", "disabled")
        .create()
}

fn closed_sign_ups() -> Application {
    app::testing::configure()
        .with_env("SIGNUPS_OPEN", "false")
        .create()
}

#[laravel::test]
async fn contributor_constraints_refuse_partial_terms_and_duplicate_names(
    _app: Application,
) -> laravel::Result<()> {
    let partial = create!(User {
        public_id: str::uuid7(),
        name: "",
        username: "Reader",
        terms_version: "2026-12-01",
    })
    .await
    .expect_err("terms timestamp must be set with the version");
    assert!(partial.to_string().contains("users_terms_together"));

    let user = create!(User {
        public_id: str::uuid7(),
        name: "",
        username: "Reader",
        terms_version: "2026-12-01",
        terms_accepted_at: laravel::now(),
    })
    .await?;
    assert_eq!(user.username.as_deref(), Some("Reader"));

    for username in ["Reader", "reader"] {
        let duplicate = create!(User {
            public_id: str::uuid7(),
            name: "",
            username: username,
            terms_version: "2026-12-01",
            terms_accepted_at: laravel::now(),
        })
        .await
        .expect_err("a username cannot be shared");
        assert!(
            duplicate
                .to_string()
                .contains("users_username_lower_unique")
        );
    }
    Ok(())
}

#[laravel::test(app = closed_sign_ups)]
async fn closed_sign_ups_have_no_form_and_refuse_registration(app: Application) {
    let mail = mail::fake();
    app.get("/sign-up")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Accounts/SignUp")
        .equals("signupsOpen", false);

    app.post("/sign-up")
        .form([
            ("email", "new@example.com"),
            ("password", "a long password"),
            ("password_confirmation", "a long password"),
        ])
        .await
        .assert_forbidden();
    mail.assert_nothing_sent();
    app.assert_database_count("users", 1).await;
}

#[laravel::test(app = disabled_sign_ups)]
async fn a_non_true_signup_setting_starts_with_signups_closed(app: Application) {
    app.get("/sign-up")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Accounts/SignUp")
        .equals("signupsOpen", false);
}

#[laravel::test(app = open_sign_ups)]
async fn verification_is_required_and_signup_cannot_set_a_password(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();
    let email = "new@example.com";
    let password = "a long password";

    app.post("/sign-up")
        .form([("email", email), ("password", password)])
        .await
        .assert_redirect_to("/check-your-email");
    mail.assert_sent_where::<Message>(|message| {
        message.has_to(email) && message.subject() == "Verify your email for PADB"
    });
    let user = User::query()
        .filter(User::email.eq(email))
        .first()
        .await?
        .unwrap();
    assert!(user.password.is_none());

    app.post("/sign-in")
        .json(serde_json::json!({ "email": email, "password": password }))
        .await
        .assert_unprocessable();

    let sent = mail.sent::<Message>();
    let link = sent[0]
        .text()
        .unwrap()
        .lines()
        .find(|line| line.starts_with("http"))
        .expect("a verification URL");
    let verified = app.get(link).await;
    verified.assert_redirect_to("/");
    let user = User::find(user.id).await?.unwrap();
    assert!(user.email_verified_at.is_some());
    assert!(user.password.is_none());
    let account = user.public_id.to_string();
    app.post("/sign-in")
        .json(serde_json::json!({ "email": email, "password": password }))
        .await
        .assert_unprocessable()
        .assert_json_path("errors.email.0", "The email or password is wrong.");
    app.get("/parks?country=GB-ENG")
        .with_cookies_from(&verified)
        .await
        .assert_redirect_to("/welcome?redirect=%2Fparks%3Fcountry%3DGB-ENG");
    app.post("/welcome")
        .json(
            serde_json::json!({"onboarding_account": account, "username":"EmailOwner","terms":"on","terms_version":"2026-12-01"}),
        )
        .with_cookies_from(&verified)
        .await
        .assert_unprocessable()
        .assert_json_path("errors.password.0", "The password field is required.");
    app.post("/welcome")
        .json(serde_json::json!({"onboarding_account": account, "username":"EmailOwner","password":"the email owner's password","terms_version":"2026-12-01"}))
        .with_cookies_from(&verified)
        .await
        .assert_unprocessable()
        .assert_json_path("errors.terms.0", "Accept the contributor terms to continue.");
    app.post("/welcome")
        .form([
            ("onboarding_account", account.as_str()),
            ("username", "EmailOwner"),
            ("password", "the email owner's password"),
            ("terms", "on"),
            ("terms_version", "2026-12-01"),
        ])
        .with_cookies_from(&verified)
        .await
        .assert_redirect_to("/");
    app.post("/sign-in")
        .json(serde_json::json!({ "email": email, "password": password }))
        .await
        .assert_unprocessable()
        .assert_json_path("errors.email.0", "The email or password is wrong.");
    app.post("/sign-in")
        .form([("email", email), ("password", "the email owner's password")])
        .await
        .assert_redirect_to("/");
    app.get(link)
        .await
        .assert_redirect_to("/sign-in-link?expired=true");
    app.post("/sign-out")
        .with_cookies_from(&verified)
        .await
        .assert_redirect_to("/");
    Ok(())
}

#[laravel::test(app = open_sign_ups)]
async fn signup_can_resend_an_expired_verification_link_without_disclosing_account_status(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();
    let email = "verify-again@example.com";
    let address = [("email", email)];
    app.post("/sign-up")
        .form(address)
        .await
        .assert_redirect_to("/check-your-email");
    let original = User::query()
        .filter(User::email.eq(email))
        .first()
        .await?
        .unwrap();
    let sent = mail.sent::<Message>();
    let expired = link_in_email(sent[0].text().unwrap());
    app.travel(61.minutes());
    app.get(expired).await.assert_forbidden();

    for _ in 0..6 {
        app.post("/sign-up")
            .form(address)
            .await
            .assert_redirect_to("/check-your-email");
    }
    let sent = mail.sent::<Message>();
    assert_eq!(
        sent.len(),
        6,
        "the original email plus at most five more in one hour"
    );
    let replacement = link_in_email(sent[1].text().unwrap());
    assert_ne!(expired, replacement);
    app.get(replacement).await.assert_redirect_to("/");
    app.travel(61.minutes());
    app.post("/sign-up")
        .form(address)
        .await
        .assert_redirect_to("/check-your-email");
    assert_eq!(mail.sent::<Message>().len(), sent.len());
    let user = User::query()
        .filter(User::email.eq(email))
        .first()
        .await?
        .unwrap();
    assert_eq!(user.id, original.id);
    assert!(user.email_verified_at.is_some());
    assert!(user.password.is_none());
    Ok(())
}

#[laravel::test(app = open_sign_ups)]
async fn a_magic_link_returns_to_the_requested_page_and_works_once(app: Application) {
    let mail = mail::fake();
    let email = "magic@example.com";
    app.post("/sign-up")
        .form([("email", email)])
        .await
        .assert_redirect_to("/check-your-email");
    let verification = mail.sent::<Message>();
    app.get(link_in_email(verification[0].text().unwrap()))
        .await
        .assert_redirect_to("/");

    app.post("/sign-in-link")
        .form([("email", email), ("redirect", "/parks?country=GB-ENG")])
        .await
        .assert_redirect_to("/check-your-email");
    let messages = mail.sent::<Message>();
    let link = link_in_email(messages[1].text().unwrap());
    let signed_in = app.get(link).await;
    signed_in.assert_redirect_to("/parks?country=GB-ENG");
    app.get("/parks?country=GB-ENG")
        .with_cookies_from(&signed_in)
        .await
        .assert_redirect_to("/welcome?redirect=%2Fparks%3Fcountry%3DGB-ENG");
    app.get(link)
        .await
        .assert_redirect_to("/sign-in-link?expired=true");
    app.get(link.split('?').next().unwrap())
        .await
        .assert_redirect_to("/sign-in-link?expired=true");
}

fn link_in_email(text: &str) -> &str {
    text.lines()
        .find(|line| line.starts_with("http"))
        .expect("an account URL")
}

#[laravel::test(app = open_sign_ups)]
async fn emailed_links_require_consent_before_switching_accounts(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();
    let current_email = "current@example.com";
    let target_email = "target@example.com";
    let password = laravel::hash::Password::from("current account password");
    let current = create!(User {
        public_id: str::uuid7(),
        name: "",
        email: current_email,
        email_verified_at: laravel::now(),
        password: &password,
    })
    .await?;
    app.post("/sign-in-link")
        .form([("email", current_email)])
        .await;
    let current_links = mail.sent::<Message>();
    let signed_in = app
        .get(link_in_email(current_links[0].text().unwrap()))
        .await;
    signed_in.assert_redirect_to("/");

    app.post("/sign-up")
        .form([("email", target_email)])
        .await
        .assert_redirect_to("/check-your-email");
    let verification = mail.sent::<Message>();
    let verify = link_in_email(verification[1].text().unwrap());
    app.get(verify)
        .with_cookies_from(&signed_in)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Accounts/ConfirmAccountSwitch")
        .equals("currentEmail", current_email)
        .equals("targetEmail", target_email);
    app.post(verify)
        .with_cookies_from(&signed_in)
        .form([("confirmed_account", "another account")])
        .await
        .assert_forbidden();
    app.get("/welcome")
        .with_cookies_from(&signed_in)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("viewer.email", current_email);
    let confirmed = current.public_id.to_string();
    let verified = app
        .post(verify)
        .with_cookies_from(&signed_in)
        .form([("confirmed_account", confirmed.as_str())])
        .await;
    verified.assert_redirect_to("/");
    app.get("/welcome")
        .with_cookies_from(&verified)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("viewer.email", target_email);
    // A second open, as after a mail scanner, points at signing in
    app.get(verify)
        .await
        .assert_redirect_to("/sign-in-link?expired=true");

    app.post("/sign-in-link")
        .form([("email", current_email)])
        .await;
    let current_links = mail.sent::<Message>();
    let current_session = app
        .get(link_in_email(current_links[2].text().unwrap()))
        .await;
    app.post("/sign-in-link")
        .form([
            ("email", target_email),
            ("redirect", "/parks?country=GB-ENG"),
        ])
        .await
        .assert_redirect_to("/check-your-email");
    let messages = mail.sent::<Message>();
    let magic = link_in_email(messages[3].text().unwrap());
    app.get(magic)
        .with_cookies_from(&current_session)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Accounts/ConfirmAccountSwitch")
        .equals("currentEmail", current_email)
        .equals("targetEmail", target_email);
    app.post(magic)
        .with_cookies_from(&current_session)
        .form([("confirmed_account", "another account")])
        .await
        .assert_forbidden();
    app.get("/welcome")
        .with_cookies_from(&current_session)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("viewer.email", current_email);
    let switched = app
        .post(magic)
        .with_cookies_from(&current_session)
        .form([("confirmed_account", confirmed.as_str())])
        .await;
    switched.assert_redirect_to("/parks?country=GB-ENG");
    app.get("/welcome")
        .with_cookies_from(&switched)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("viewer.email", target_email);
    app.get(magic)
        .await
        .assert_redirect_to("/sign-in-link?expired=true");
    Ok(())
}

#[laravel::test(app = open_sign_ups)]
async fn link_requests_are_generic_and_limited_by_ip_and_address(app: Application) {
    let mail = mail::fake();
    let email = "quotas@example.com";
    let other_email = "other-quotas@example.com";
    app.post("/sign-up")
        .form([("email", email)])
        .await
        .assert_redirect();
    let messages = mail.sent::<Message>();
    app.get(link_in_email(messages[0].text().unwrap()))
        .await
        .assert_redirect();
    app.post("/sign-up")
        .form([("email", other_email)])
        .await
        .assert_redirect();
    let messages = mail.sent::<Message>();
    app.get(link_in_email(messages[1].text().unwrap()))
        .await
        .assert_redirect();

    for (route, subject, limit) in [
        ("/sign-in-link", "Sign in to PADB", 5),
        ("/forgot-password", "Reset your PADB password", 3),
    ] {
        for number in 0..6 {
            app.post(route)
                .with_ip([192, 0, 2, number + 1])
                .form([(
                    "email",
                    if number % 2 == 0 {
                        email
                    } else {
                        "QUOTAS@example.com"
                    },
                )])
                .await
                .assert_redirect_to("/check-your-email");
            if route == "/forgot-password" && number < 3 {
                let sent = mail.sent::<Message>();
                let link = link_in_email(sent.last().unwrap().text().unwrap());
                let token = link
                    .split("/reset-password/")
                    .nth(1)
                    .unwrap()
                    .split('?')
                    .next()
                    .unwrap();
                app.post("/reset-password")
                    .form([
                        ("email", email),
                        ("token", token),
                        ("password", "a new long password"),
                    ])
                    .await
                    .assert_redirect_to("/sign-in");
            }
        }
        for _ in 0..5 {
            app.post(route)
                .with_ip([192, 0, 2, 100])
                .form([("email", "unknown@example.com")])
                .await
                .assert_redirect_to("/check-your-email");
        }
        app.post(route)
            .with_ip([192, 0, 2, 100])
            .form([("email", "unknown@example.com")])
            .await
            .assert_status(429);
        assert_eq!(
            mail.sent::<Message>()
                .iter()
                .filter(|message| message.subject() == subject)
                .count(),
            limit
        );
    }
    app.assert_database_missing("users", serde_json::json!({"email": "unknown@example.com"}))
        .await;
    app.post("/sign-in-link")
        .form([("email", other_email)])
        .await
        .assert_redirect();
    mail.assert_sent_where::<Message>(|message| {
        message.has_to(other_email) && message.subject() == "Sign in to PADB"
    });

    app.travel(61.minutes());
    app.post("/sign-in-link")
        .form([("email", email)])
        .await
        .assert_redirect();
    assert_eq!(
        mail.sent::<Message>()
            .iter()
            .filter(|message| message.has_to(email) && message.subject() == "Sign in to PADB")
            .count(),
        6
    );
}

#[laravel::test]
async fn failed_password_sign_ins_are_generic_and_throttled(app: Application) {
    for _ in 0..5 {
        app.post("/sign-in")
            .json(serde_json::json!({"email": "unknown@example.com", "password": "incorrect"}))
            .await
            .assert_unprocessable()
            .assert_json_path("errors.email.0", "The email or password is wrong.");
    }
    app.post("/sign-in")
        .json(serde_json::json!({"email": "unknown@example.com", "password": "incorrect"}))
        .await
        .assert_status(429);
}

fn behind_traefik() -> Application {
    app::testing::configure()
        .with_env("TRUSTED_PROXIES", "10.0.1.0/24")
        .with_env("SIGNUPS_OPEN", "true")
        .create()
}

async fn fail_sign_in(
    app: &Application,
    peer: [u8; 4],
    client: &str,
) -> laravel::testing::TestResponse {
    app.post("/sign-in")
        .with_ip(peer)
        .header("X-Forwarded-For", client)
        .json(serde_json::json!({"email": "unknown@example.com", "password": "incorrect"}))
        .await
}

#[laravel::test(app = behind_traefik)]
async fn sign_ins_through_a_trusted_proxy_are_throttled_per_client(app: Application) {
    for _ in 0..5 {
        fail_sign_in(&app, [10, 0, 1, 24], "203.0.113.1")
            .await
            .assert_unprocessable();
    }
    fail_sign_in(&app, [10, 0, 1, 24], "203.0.113.1")
        .await
        .assert_status(429);
    fail_sign_in(&app, [10, 0, 1, 24], "203.0.113.2")
        .await
        .assert_unprocessable();
}

#[laravel::test(app = behind_traefik)]
async fn forwarded_addresses_from_untrusted_peers_are_ignored(app: Application) {
    for _ in 0..5 {
        fail_sign_in(&app, [192, 0, 2, 7], "203.0.113.1")
            .await
            .assert_unprocessable();
    }
    fail_sign_in(&app, [192, 0, 2, 7], "203.0.113.2")
        .await
        .assert_status(429);
}

#[laravel::test(app = behind_traefik)]
async fn emailed_links_use_the_scheme_a_trusted_proxy_forwards(app: Application) {
    let mail = mail::fake();
    for (peer, email) in [
        ([10, 0, 1, 24], "proxied@example.com"),
        ([192, 0, 2, 7], "direct@example.com"),
    ] {
        app.post("/sign-up")
            .with_ip(peer)
            .header("X-Forwarded-Proto", "https")
            .form([("email", email)])
            .await
            .assert_redirect();
    }
    let link = |email: &str| {
        let sent = mail.sent::<Message>();
        let message = sent.iter().find(|message| message.has_to(email)).unwrap();
        link_in_email(message.text().unwrap()).to_owned()
    };
    assert!(link("proxied@example.com").starts_with("https://"));
    assert!(link("direct@example.com").starts_with("http://"));
}

#[laravel::test(app = open_sign_ups)]
async fn onboarding_refuses_taken_names_ignoring_case(app: Application) -> laravel::Result<()> {
    create!(User {
        public_id: str::uuid7(),
        name: "",
        username: "Reader",
        terms_version: "2026-12-01",
        terms_accepted_at: laravel::now(),
    })
    .await?;
    let mail = mail::fake();
    app.post("/sign-up")
        .form([("email", "onboarding@example.com")])
        .await
        .assert_redirect();
    let messages = mail.sent::<Message>();
    let signed_in = app.get(link_in_email(messages[0].text().unwrap())).await;
    let user = User::query()
        .filter(User::email.eq("onboarding@example.com"))
        .first()
        .await?
        .unwrap();
    for username in ["Reader", "reader"] {
        app.post("/welcome")
            .json(
                serde_json::json!({"onboarding_account":user.public_id.to_string(),"username":username,"password":"the welcome password","terms":"on","terms_version":"2026-12-01"}),
            )
            .with_cookies_from(&signed_in)
            .await
            .assert_unprocessable()
            .assert_json_path(
                "errors.username.0",
                "That username is taken. Choose another.",
            );
    }
    Ok(())
}

#[laravel::test(app = open_sign_ups)]
async fn onboarding_returns_to_the_page_and_cannot_be_repeated(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();
    app.post("/sign-up")
        .form([("email", "welcome@example.com")])
        .await
        .assert_redirect();
    let messages = mail.sent::<Message>();
    let signed_in = app.get(link_in_email(messages[0].text().unwrap())).await;
    let account = User::query()
        .filter(User::email.eq("welcome@example.com"))
        .first()
        .await?
        .unwrap()
        .public_id
        .to_string();
    let gate = app
        .get("/parks?country=GB-ENG")
        .with_cookies_from(&signed_in)
        .await;
    gate.assert_redirect_contains("/welcome");
    let welcome = app
        .get(gate.header("location").unwrap())
        .with_cookies_from(&gate)
        .await;
    welcome
        .assert_ok()
        .assert_inertia()
        .component("Accounts/Welcome")
        .equals("onboardingAccount", account.as_str())
        .equals("viewer.username", serde_json::Value::Null)
        .equals("redirect", "/parks?country=GB-ENG");
    let form = [
        ("onboarding_account", account.as_str()),
        ("username", "ParksFan"),
        ("password", "the welcome password"),
        ("terms", "on"),
        ("terms_version", "2026-12-01"),
        ("redirect", "/parks?country=GB-ENG"),
    ];
    app.post("/welcome")
        .json(serde_json::json!({"onboarding_account":account,"username":"ParksFan","password":"the welcome password","terms":"on","terms_version":"1900-01-01"}))
        .with_cookies_from(&welcome)
        .await
        .assert_unprocessable()
        .assert_json_path(
            "errors.terms.0",
            "The contributor terms have changed. Read and accept the current version.",
        );
    let onboarded = app
        .post("/welcome")
        .form(form)
        .with_cookies_from(&welcome)
        .await;
    onboarded.assert_redirect_to("/parks?country=GB-ENG");
    let contributor = User::query()
        .filter(User::username.eq("ParksFan"))
        .first()
        .await?
        .unwrap();
    assert!(contributor.joined_at.is_some());
    assert_eq!(contributor.joined_at, contributor.terms_accepted_at);
    app.get("/parks?country=GB-ENG")
        .with_cookies_from(&onboarded)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("viewer.username", "ParksFan");
    app.post("/welcome")
        .form(form)
        .with_cookies_from(&onboarded)
        .await
        .assert_forbidden();
    Ok(())
}

#[laravel::test(app = open_sign_ups)]
async fn a_stale_welcome_form_cannot_onboard_a_different_account(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();
    let first_email = "first@example.com";
    let second_email = "second@example.com";
    for email in [first_email, second_email] {
        app.post("/sign-up")
            .form([("email", email)])
            .await
            .assert_redirect();
    }
    let users = User::query();
    let first = users
        .filter(User::email.eq(first_email))
        .first()
        .await?
        .unwrap();
    let second = User::query()
        .filter(User::email.eq(second_email))
        .first()
        .await?
        .unwrap();
    let account = first.public_id.to_string();
    let messages = mail.sent::<Message>();
    let session = app.get(link_in_email(messages[0].text().unwrap())).await;
    app.get("/welcome")
        .with_cookies_from(&session)
        .await
        .assert_inertia()
        .equals("onboardingAccount", account.as_str());
    let switched = app
        .post(link_in_email(messages[1].text().unwrap()))
        .form([("confirmed_account", account.as_str())])
        .with_cookies_from(&session)
        .await;
    switched.assert_redirect_to("/");

    let stale = app
        .post("/welcome")
        .form([
            ("onboarding_account", account.as_str()),
            ("username", "StaleName"),
            ("password", "the welcome password"),
            ("terms", "on"),
            ("terms_version", "2026-12-01"),
            ("redirect", "/parks"),
        ])
        .with_cookies_from(&switched)
        .await;
    stale.assert_redirect_to("/welcome?redirect=%2Fparks");
    app.get("/welcome?redirect=%2Fparks")
        .with_cookies_from(&stale)
        .await
        .assert_inertia()
        .equals("onboardingAccount", second.public_id.to_string())
        .equals(
            "errors.onboarding_account",
            "The signed-in account changed. Fill in the form again for this account.",
        );
    for id in [first.id, second.id] {
        let user = User::find(id).await?.unwrap();
        assert!(user.username.is_none());
        assert!(user.password.is_none());
        assert!(user.terms_accepted_at.is_none());
    }
    Ok(())
}

#[laravel::test(app = open_sign_ups)]
async fn an_unverified_user_can_reset_their_password_but_still_needs_verification(
    app: Application,
) {
    let mail = mail::fake();
    let email = "unverified-reset@example.com";
    app.post("/sign-up")
        .form([("email", email)])
        .await
        .assert_redirect_to("/check-your-email");
    app.post("/forgot-password")
        .form([("email", email)])
        .await
        .assert_redirect_to("/check-your-email");
    let reset = mail
        .sent::<Message>()
        .into_iter()
        .find(|message| message.subject() == "Reset your PADB password")
        .expect("an unverified account receives a reset link");
    let link = link_in_email(reset.text().unwrap());
    let token = link
        .split("/reset-password/")
        .nth(1)
        .unwrap()
        .split('?')
        .next()
        .unwrap();

    app.post("/reset-password")
        .form([
            ("email", email),
            ("token", token),
            ("password", "the new password"),
        ])
        .await
        .assert_redirect_to("/sign-in");
    for _ in 0..6 {
        app.post("/sign-in")
            .json(serde_json::json!({ "email": email, "password": "the new password" }))
            .await
            .assert_unprocessable()
            .assert_json_path(
                "errors.email.0",
                "Check your email to finish setting up your account.",
            );
    }
    let messages = mail.sent::<Message>();
    let verification_message = messages.last().unwrap();
    assert_eq!(verification_message.subject(), "Verify your email for PADB");
    let verification = link_in_email(verification_message.text().unwrap());
    let verified = app.get(verification).await;
    verified.assert_redirect_to("/");
    app.get("/")
        .with_cookies_from(&verified)
        .await
        .assert_redirect_contains("/welcome");
    app.post("/sign-in")
        .json(serde_json::json!({ "email": email, "password": "the new password" }))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "errors.email.0",
            "Use a sign-in link to finish setting up your account.",
        );
}

#[laravel::test(app = open_sign_ups)]
async fn password_reset_replaces_the_password_and_uses_up_the_link(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();
    let email = "reset@example.com";
    app.post("/sign-up")
        .form([("email", email)])
        .await
        .assert_redirect_to("/check-your-email");
    let messages = mail.sent::<Message>();
    let signed_in = app.get(link_in_email(messages[0].text().unwrap())).await;
    let account = User::query()
        .filter(User::email.eq(email))
        .first()
        .await?
        .unwrap()
        .public_id
        .to_string();
    app.post("/welcome")
        .form([
            ("onboarding_account", account.as_str()),
            ("username", "ResetReader"),
            ("password", "the welcome password"),
            ("terms", "on"),
            ("terms_version", "2026-12-01"),
        ])
        .with_cookies_from(&signed_in)
        .await
        .assert_redirect();
    app.post("/forgot-password")
        .form([("email", email)])
        .await
        .assert_redirect_to("/check-your-email");
    let messages = mail.sent::<Message>();
    let link = link_in_email(messages[1].text().unwrap());
    let token = link
        .split("/reset-password/")
        .nth(1)
        .unwrap()
        .split('?')
        .next()
        .unwrap();
    app.get(link).await.assert_ok();
    let reset = [
        ("email", email),
        ("token", token),
        ("password", "the new password"),
    ];
    app.post("/reset-password")
        .form(reset)
        .await
        .assert_redirect_to("/sign-in");
    app.get(link)
        .await
        .assert_redirect_to("/forgot-password?expired=true");
    app.post("/reset-password")
        .form(reset)
        .await
        .assert_redirect_to("/forgot-password?expired=true");
    app.post("/sign-in")
        .json(serde_json::json!({ "email": email, "password": "the welcome password" }))
        .await
        .assert_unprocessable();
    app.post("/sign-in")
        .form([("email", email), ("password", "the new password")])
        .await
        .assert_redirect();
    Ok(())
}
