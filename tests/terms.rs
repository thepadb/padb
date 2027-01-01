use app::models::User;
use laravel::hash::Password;
use laravel::model::create;
use laravel::str;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

const CURRENT: &str = "2026-12-01";
const OLD: &str = "2000-01-01";

#[laravel::test]
async fn only_an_onboarded_contributor_on_old_terms_is_asked(
    app: Application,
) -> laravel::Result<()> {
    let newcomer = create!(User {
        public_id: str::uuid7(),
        name: "",
        email: "new@example.com",
    })
    .await?;
    app.get("/welcome")
        .acting_as(&newcomer)
        .await
        .assert_inertia()
        .equals("viewer.needsTerms", false);
    app.get("/accept-terms")
        .acting_as(&newcomer)
        .await
        .assert_redirect_to("/welcome?redirect=%2Faccept-terms");
    app.post("/accept-terms")
        .acting_as(&newcomer)
        .form([("terms_version", CURRENT)])
        .await
        .assert_redirect_to("/welcome?redirect=%2Faccept-terms");
    app.post("/accept-terms")
        .json(serde_json::json!({ "terms_version": CURRENT }))
        .await
        .assert_status(401);
    assert!(
        User::find(newcomer.id)
            .await?
            .unwrap()
            .terms_version
            .is_none()
    );
    Ok(())
}

#[laravel::test]
async fn accepting_current_terms_updates_both_fields_and_allows_saving(
    app: Application,
) -> laravel::Result<()> {
    let old_timestamp = Timestamp::from_second(946_684_800).unwrap();
    let contributor = create!(User {
        public_id: str::uuid7(),
        name: "",
        email: "reader@example.com",
        username: "Reader",
        password: Password::from("a long test password"),
        terms_version: OLD,
        terms_accepted_at: old_timestamp,
        review_passed_at: old_timestamp,
    })
    .await?;
    app.get("/accept-terms")
        .acting_as(&contributor)
        .await
        .assert_inertia()
        .component("Accounts/AcceptTerms")
        .equals("viewer.needsTerms", true)
        .equals("termsVersion", CURRENT);
    app.post("/parks")
        .acting_as(&contributor)
        .json(serde_json::json!({ "name": "Terms Park", "country": "GB-ENG" }))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "errors.terms_outdated.0",
            "Accept the current contributor terms before saving.",
        );
    app.post("/accept-terms")
        .acting_as(&contributor)
        .json(serde_json::json!({ "terms_version": OLD }))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "errors.terms_version.0",
            "These terms have changed. Reload the page to read the current ones.",
        );
    let still_old = User::find(contributor.id).await?.unwrap();
    assert_eq!(still_old.terms_version.as_deref(), Some(OLD));
    assert_eq!(still_old.terms_accepted_at, Some(old_timestamp));

    app.post("/accept-terms")
        .acting_as(&contributor)
        .form([("terms_version", CURRENT), ("redirect", "//example.com")])
        .await
        .assert_redirect_to("/");
    let accepted = User::find(contributor.id).await?.unwrap();
    assert_eq!(accepted.terms_version.as_deref(), Some(CURRENT));
    assert!(accepted.terms_accepted_at > Some(old_timestamp));

    app.post("/accept-terms")
        .acting_as(&accepted)
        .form([("terms_version", CURRENT), ("redirect", "/parks/new")])
        .await
        .assert_redirect_to("/parks/new");
    let current = User::find(contributor.id).await?.unwrap();
    assert_eq!(current.terms_accepted_at, accepted.terms_accepted_at);
    app.get("/parks/new")
        .acting_as(&current)
        .await
        .assert_inertia()
        .component("Parks/New")
        .equals("viewer.needsTerms", false);
    app.post("/parks")
        .acting_as(&current)
        .form([("name", "Terms Park"), ("country", "GB-ENG")])
        .await
        .assert_redirect_contains("-terms-park");
    Ok(())
}
