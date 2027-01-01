use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use app::models::{Change, Park, Revision, RevisionState, Role, User};
use laravel::db::Json;
use laravel::hash::Password;
use laravel::model::create;
use laravel::str::{Uuid, uuid7};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn low_threshold() -> Application {
    app::testing::configure()
        .with_env("REVIEW_THRESHOLD", "1")
        .create()
}

async fn contributor(username: &str, role: Role) -> laravel::Result<User> {
    review_contributor(username, role, false).await
}

async fn review_contributor(username: &str, role: Role, passed: bool) -> laravel::Result<User> {
    create!(User {
        public_id: uuid7(),
        name: "",
        email: format!("{username}@example.com"),
        username,
        password: Password::from("a long test password"),
        role,
        review_passed_at: passed.then(laravel::now),
        email_verified_at: laravel::now(),
        terms_accepted_at: laravel::now(),
        terms_version: "2026-12-01",
    })
    .await
}

#[laravel::test]
async fn a_new_contributors_park_waits_in_your_revisions(app: Application) -> laravel::Result<()> {
    let contributor = contributor("Editor", Role::Contributor).await?;
    app.post("/parks")
        .acting_as(&contributor)
        .form([("name", "Pending Park"), ("country", "GB-ENG")])
        .await
        .assert_redirect_to("/settings?created=pending#your-revisions");
    app.get("/api/v1/parks")
        .await
        .assert_ok()
        .assert_json_count_at("parks", 0);
    app.assert_database_count("revisions", 1).await;
    app.assert_database_empty("changes").await;
    app.get("/settings")
        .acting_as(&contributor)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.revisions.0.record.name", "Pending Park")
        .equals("revisions.revisions.0.state", "pending");
    Ok(())
}

async fn latest(author: &User) -> laravel::Result<Revision> {
    Ok(Revision::query()
        .filter(Revision::contributor_id.eq(author.id))
        .order_by(Revision::id.desc())
        .first()
        .await?
        .unwrap())
}

async fn create_park(app: &Application, author: &User, name: &str) -> laravel::Result<Revision> {
    app.post("/parks")
        .acting_as(author)
        .form([("name", name), ("country", "GB-ENG")])
        .await
        .assert_status(302);
    latest(author).await
}

async fn change_country(
    app: &Application,
    author: &User,
    park: Uuid,
    version: &str,
    country: &str,
) -> laravel::Result<Revision> {
    app.post(format!("/parks/{park}/country"))
        .acting_as(author)
        .form([("country", country), ("version", version)])
        .await
        .assert_redirect_to(format!("/parks/{park}"));
    latest(author).await
}

async fn passed(username: &str, role: Role) -> laravel::Result<User> {
    review_contributor(username, role, true).await
}

#[laravel::test]
async fn your_revisions_filters_and_pages_only_your_saves(app: Application) -> laravel::Result<()> {
    let author = contributor("Author", Role::Contributor).await?;
    let editor = passed("Editor", Role::Contributor).await?;
    let park = create_park(&app, &editor, "Existing Park").await?.record_id;
    let other = create_park(&app, &author, "Other Park").await?;
    let first = change_country(&app, &author, park, "0", "IE").await?;
    let last = change_country(&app, &author, park, "0", "FR").await?;
    let listing = format!("/settings?record_id={park}&state=pending");
    app.get(&listing)
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("revisions.revisions", 2)
        .equals("revisions.revisions.0.id", last.id.to_string())
        .equals("revisions.revisions.1.id", first.id.to_string());
    app.get(format!("{listing}&after={}", last.id))
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("revisions.revisions", 1)
        .equals("revisions.revisions.0.id", first.id.to_string());
    app.get("/settings")
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("revisions.revisions", 3)
        .equals("revisions.revisions.2.id", other.id.to_string());
    app.get(&listing)
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("revisions.revisions", 0);
    for query in ["state=withdrawn", "record_id=nope", "after=nope"] {
        app.get(format!("/settings?{query}"))
            .acting_as(&author)
            .await
            .assert_status(400);
    }
    app.get(&listing).await.assert_status(302);
    let next = format!(
        "/settings/revisions?record_id={park}&state=pending&after={}",
        last.id
    );
    app.get(&next)
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_json_count_at("revisions", 1)
        .assert_json_path("revisions.0.id", first.id.to_string());
    app.get(&next)
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_json_count_at("revisions", 0);
    app.get(&next)
        .header("Accept", "application/json")
        .await
        .assert_status(401);
    Ok(())
}

#[laravel::test]
async fn standing_changes_only_when_an_acceptance_reaches_the_default_threshold(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Author", Role::Contributor).await?;
    let moderator = passed("Moderator", Role::Moderator).await?;
    let rejected = create_park(&app, &author, "Rejected").await?;
    let withdrawn = create_park(&app, &author, "Withdrawn").await?;
    app.post(format!("/revisions/{}/reject", rejected.id))
        .acting_as(&moderator)
        .await
        .assert_redirect_to("/review");
    app.post(format!("/revisions/{}/withdraw", withdrawn.id))
        .acting_as(&author)
        .await
        .assert_redirect_to("/settings#your-revisions");
    let mut decisions = Vec::new();
    for index in 0..11 {
        decisions.push(create_park(&app, &author, &format!("Park {index}")).await?);
    }
    let waiting = create_park(&app, &author, "Waiting").await?;
    for (index, revision) in decisions.iter().enumerate() {
        app.post(format!("/revisions/{}/accept", revision.id))
            .acting_as(&moderator)
            .await
            .assert_redirect_to("/review");
        let author = User::find(author.id).await?.unwrap();
        assert_eq!(author.review_passed_at.is_some(), index == 10);
        assert_eq!(
            Revision::find(waiting.id).await?.unwrap().state,
            RevisionState::Pending
        );
    }
    app.get("/review")
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.author_in_review", false);
    app.post(format!("/revisions/{}/reject", decisions[10].id))
        .acting_as(&moderator)
        .await
        .assert_redirect_to("/review?tab=recent");
    let author = User::find(author.id).await?.unwrap();
    assert!(author.review_passed_at.is_some());
    assert_eq!(
        create_park(&app, &author, "Live").await?.state,
        RevisionState::Accepted
    );
    Ok(())
}

#[laravel::test(app = low_threshold)]
async fn a_lower_threshold_does_not_pass_a_contributor_until_the_next_acceptance(
    app: Application,
) -> laravel::Result<()> {
    let mut author = passed("Author", Role::Contributor).await?;
    assert_eq!(
        create_park(&app, &author, "Already Live").await?.state,
        RevisionState::Accepted
    );
    laravel::model::update!(author {
        review_passed_at: None
    })
    .await?;
    let waiting = create_park(&app, &author, "Waiting").await?;
    assert_eq!(waiting.state, RevisionState::Pending);
    let moderator = passed("Moderator", Role::Moderator).await?;
    app.post(format!("/revisions/{}/accept", waiting.id))
        .acting_as(&moderator)
        .await
        .assert_redirect_to("/review");
    assert!(
        User::find(author.id)
            .await?
            .unwrap()
            .review_passed_at
            .is_some()
    );
    Ok(())
}

#[laravel::test]
async fn queue_tabs_page_in_their_own_order(app: Application) -> laravel::Result<()> {
    let author = contributor("Author", Role::Contributor).await?;
    let moderator = passed("Moderator", Role::Moderator).await?;
    let trusted = passed("Trusted", Role::TrustedContributor).await?;
    let mut revisions = Vec::new();
    for index in 0..21 {
        revisions.push(create_park(&app, &author, &format!("Park {index}")).await?);
    }
    for tab in ["recent", "rejected"] {
        app.get(format!("/review?tab={tab}&after={}", revisions[0].id))
            .acting_as(&trusted)
            .await
            .assert_status(400);
    }
    app.get("/review?tab=withdrawn")
        .acting_as(&trusted)
        .await
        .assert_status(400);
    for tab in ["pending", "recent", "rejected"] {
        let url = format!("/review?tab={tab}");
        if tab != "pending" {
            let action = if tab == "recent" { "accept" } else { "reject" };
            for revision in &revisions {
                app.post(format!("/revisions/{}/{action}", revision.id))
                    .acting_as(&moderator)
                    .form([("reason", "")])
                    .await
                    .assert_status(302);
            }
        }
        let (first, cursor, last) = if tab == "pending" {
            (0, 19, 20)
        } else {
            (20, 1, 0)
        };
        let revision_reads = Arc::new(AtomicUsize::new(0));
        if tab == "pending" {
            let revision_reads = Arc::clone(&revision_reads);
            laravel::db::listen(move |query| {
                if query.read && query.sql.contains("revisions") {
                    revision_reads.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
        app.get(&url)
            .acting_as(&trusted)
            .await
            .assert_ok()
            .assert_inertia()
            .has_count("revisions", 20)
            .equals("revisions.0.id", revisions[first].id.to_string())
            .equals("next", revisions[cursor].id.to_string())
            .equals("revisions.0.author_in_review", tab == "pending")
            .equals("revisions.0.accepted", if tab == "recent" { 21 } else { 0 })
            .equals(
                "revisions.0.rejected",
                if tab == "rejected" { 21 } else { 0 },
            );
        if tab == "pending" {
            assert_eq!(revision_reads.load(Ordering::Relaxed), 3);
        }
        app.get(format!("{url}&after={}", revisions[cursor].id))
            .acting_as(&trusted)
            .await
            .assert_ok()
            .assert_inertia()
            .has_count("revisions", 1)
            .equals("revisions.0.id", revisions[last].id.to_string())
            .equals("next", Value::Null);
        app.get(format!("{url}&after={}", uuid7()))
            .acting_as(&trusted)
            .await
            .assert_status(400);
        app.get(&url).acting_as(&author).await.assert_status(403);
    }
    Ok(())
}

#[tokio::test]
async fn acceptance_waiting_for_removal_finds_the_pending_revision_rejected() -> laravel::Result<()>
{
    use laravel::db;

    app::testing::with_truncated_database(async |app| {
        let (editor, author, moderator) = app
            .scope(async || {
                Ok::<_, laravel::Error>((
                    passed("Editor", Role::Moderator).await?,
                    contributor("Author", Role::Contributor).await?,
                    passed("Moderator", Role::Moderator).await?,
                ))
            })
            .await?;
        let creation = app
            .scope(async || create_park(app, &editor, "Park").await)
            .await?;
        let park = creation.record_id;
        let pending = app
            .scope(async || change_country(app, &author, park, "0", "FR").await)
            .await?;
        let accept = format!("/revisions/{}/accept", pending.id);
        let reject = format!("/revisions/{}/reject", creation.id);

        let (held, locked) = tokio::sync::oneshot::channel();
        let (release, released) = tokio::sync::oneshot::channel();
        let row_lock = app.scope(async || {
            db::default_connection()?
                .outside_transaction()
                .transaction(async |tx| {
                    tx.query("SELECT id FROM parks WHERE id = CAST($1 AS uuid) FOR UPDATE")
                        .bind(park.to_string())
                        .select()
                        .await?;
                    let holder = tx.query("SELECT pg_backend_pid()::bigint").scalar::<i64>().await?;
                    held.send(holder).unwrap();
                    released.await.unwrap();
                    Ok::<_, laravel::Error>(())
                })
                .await
        });
        let actions = async {
            let holder = locked.await.unwrap();
            let removal = app
                .post(&reject)
                .acting_as(&editor)
                .form([("reason", "Duplicate")]);
            let accepting = app.post(&accept).acting_as(&moderator);
            let removal = async { removal.await };
            tokio::pin!(removal);
            // Released only once the removal is blocked on the Park, so it holds the record and the Accept queues behind
            // it however slowly the removal starts
            loop {
                let blocked = app.scope(async || {
                    db::query!("SELECT count(*) FROM pg_stat_activity WHERE {holder} = ANY(pg_blocking_pids(pid))")
                        .scalar::<i64>()
                        .await
                });
                tokio::select! {
                    _ = &mut removal => panic!("removal did not wait for the Park lock"),
                    blocked = blocked => if blocked.unwrap().unwrap_or(0) > 0 { break },
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            release.send(()).unwrap();
            tokio::join!(removal, accepting)
        };
        let (lock, (removed, accepted)) = tokio::join!(row_lock, actions);
        lock?;
        removed.assert_redirect_to("/review?tab=recent");
        accepted.assert_status(409);
        let stored = app
            .scope(async || Revision::find(pending.id).await)
            .await?
            .unwrap();
        assert!(stored.rejected_with_record);
        assert!(stored.accepted_at.is_none());
        app.get(format!("/api/v1/parks/{park}"))
            .await
            .assert_status(410);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn a_review_of_a_system_save_does_not_wait_for_a_foreign_key_lock() -> laravel::Result<()> {
    use laravel::db;
    use std::time::Duration;

    app::testing::with_truncated_database(async |app| {
        let (moderator, creation) = app.scope(async || {
            let moderator = passed("Moderator", Role::Moderator).await?;
            let creation = create_park(app, &moderator, "System Park").await?;
            create!(User { public_id: uuid7(), name: "", username: "system" }).await?;
            let id = creation.id;
            db::query!("UPDATE revisions SET contributor_id = (SELECT id FROM users WHERE username = 'system')
                        WHERE id = {id}").statement().await?;
            Ok::<_, laravel::Error>((moderator, creation))
        }).await?;
        app.scope(async || {
            db::default_connection()?.outside_transaction().transaction(async |tx| {
                tx.query("SELECT id FROM users WHERE username = 'system' FOR KEY SHARE").select().await?;
                tokio::time::timeout(Duration::from_secs(3), async {
                    app.post(format!("/revisions/{}/reject", creation.id))
                        .acting_as(&moderator)
                        .await
                        .assert_redirect_to("/review?tab=recent");
                }).await.expect("review must not wait on a revision insert's foreign key lock");
                Ok(())
            }).await
        }).await
    }).await
}

#[laravel::test]
async fn deleting_a_pending_creation_erases_payload_without_making_it_public(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Author", Role::Contributor).await?;
    let admin = passed("Admin", Role::Admin).await?;
    let creation = create_park(&app, &author, "Private Park").await?;
    let park = creation.record_id;
    app.command(&format!("delete-park {park} --as Admin --reason Legal"))
        .await
        .assert_successful();
    app.get(format!("/api/v1/parks/{park}"))
        .await
        .assert_not_found();
    app.get("/review")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("revisions", 0);
    app.get("/review?tab=rejected")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.erased", true)
        .equals("revisions.0.rejected_reason", "Legal");
    assert_eq!(
        Revision::find(creation.id).await?.unwrap().state,
        RevisionState::Rejected
    );
    Ok(())
}

#[laravel::test]
async fn revision_state_is_generated_and_invalid_metadata_is_refused(
    app: Application,
) -> laravel::Result<()> {
    use laravel::db;

    let author = contributor("Author", Role::Contributor).await?;
    let reviewer = passed("Reviewer", Role::Moderator).await?;
    let id = create_park(&app, &author, "Park").await?.id;
    for (query, constraint) in [
        (
            db::query!("UPDATE revisions SET accepted_by = contributor_id"),
            "revisions_acceptance",
        ),
        (
            db::query!("UPDATE revisions SET rejected_at = now()"),
            "revisions_rejection",
        ),
        (
            db::query!("UPDATE revisions SET rejected_by = contributor_id"),
            "revisions_rejection",
        ),
        (
            db::query!("UPDATE revisions SET rejected_reason = 'reason'"),
            "revisions_rejection",
        ),
        (
            db::query!("UPDATE revisions SET superseded_fields = '[\"country\"]'"),
            "revisions_superseded_fields",
        ),
        (
            db::query!("UPDATE revisions SET kept_fields = '[\"country\"]'"),
            "revisions_kept_fields",
        ),
        (
            db::query!("UPDATE revisions SET rejected_with_record = true"),
            "revisions_rejection",
        ),
        (
            db::query!("UPDATE revisions SET erased_at = now()"),
            "revisions_erasure",
        ),
        (
            db::query!("UPDATE revisions SET erased_by = contributor_id"),
            "revisions_erasure",
        ),
    ] {
        let error = db::transaction(async move |_| {
            query.statement().await?;
            Ok(())
        })
        .await
        .expect_err(constraint);
        assert!(error.to_string().contains(constraint), "{error}");
    }
    assert_eq!(
        Revision::find(id).await?.unwrap().state,
        RevisionState::Pending
    );
    for (action, state) in [
        ("accept", RevisionState::Accepted),
        ("reject", RevisionState::Rejected),
    ] {
        app.post(format!("/revisions/{id}/{action}"))
            .acting_as(&reviewer)
            .form([("reason", "")])
            .await
            .assert_status(302);
        let revision = Revision::find(id).await?.unwrap();
        assert_eq!(revision.state, state);
        assert_eq!(
            revision.counts_as_rejection,
            state == RevisionState::Rejected
        );
    }
    Ok(())
}

#[laravel::test]
async fn the_queue_is_role_gated_and_a_creation_appears_only_after_accept(
    app: Application,
) -> laravel::Result<()> {
    let mut author = contributor("Author", Role::Moderator).await?;
    let moderator = contributor("Moderator", Role::Moderator).await?;
    let trusted = contributor("Trusted", Role::TrustedContributor).await?;
    let reader = contributor("Reader", Role::Contributor).await?;
    let creation = create_park(&app, &author, "Proposed Park").await?;
    let park = creation.record_id;
    let accept = format!("/revisions/{}/accept", creation.id);
    app.get(format!("/api/v1/parks/{park}"))
        .await
        .assert_not_found();
    app.get("/review")
        .acting_as(&reader)
        .await
        .assert_status(403);
    app.get("/review")
        .acting_as(&trusted)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.record_name", "Proposed Park")
        .equals("revisions.0.can_accept", false);
    app.post(&accept)
        .acting_as(&trusted)
        .await
        .assert_status(403);
    app.post(&accept)
        .acting_as(&author)
        .await
        .assert_status(403);
    app.post(&accept)
        .acting_as(&moderator)
        .await
        .assert_redirect_to("/review");
    app.post(&accept)
        .acting_as(&moderator)
        .await
        .assert_status(409);
    app.get(format!("/api/v1/parks/{park}"))
        .await
        .assert_ok()
        .assert_json_path("name", "Proposed Park");
    author = User::find(author.id).await?.unwrap();
    app.get("/settings")
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.revisions.0.state", "accepted");
    Ok(())
}

#[laravel::test]
async fn changed_fields_are_skipped_even_after_the_value_changes_back(
    app: Application,
) -> laravel::Result<()> {
    let editor = passed("Live", Role::Contributor).await?;
    let author = contributor("Author", Role::Contributor).await?;
    let moderator = contributor("Moderator", Role::Moderator).await?;
    let park = create_park(&app, &editor, "Park").await?.record_id;
    let pending = change_country(&app, &author, park, "0", "IE").await?;
    assert_eq!(
        serde_json::to_value(pending.changes.0)?,
        json!({"country": {"from": "GB-ENG", "to": "IE"}})
    );
    app.get("/api/v1/parks")
        .await
        .assert_ok()
        .assert_json_path("parks.0.country", "GB-ENG");
    let private = create_park(&app, &author, "Private Proposal").await?;
    let history = app.get("/api/v1/contributors/Author/revisions").await;
    history
        .assert_ok()
        .assert_json_count_at("revisions", 1)
        .assert_json_path("revisions.0.id", pending.id.to_string())
        .assert_json_path("revisions.0.state", "pending");
    assert!(!history.text().contains("Private Proposal"));
    app.get(format!("/api/v1/parks/{}", private.record_id))
        .await
        .assert_not_found();
    app.get(format!("/parks/{park}"))
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("pending_revisions", 1)
        .equals("park.country", "GB-ENG");
    change_country(&app, &editor, park, "0", "FR").await?;
    change_country(&app, &editor, park, "1", "GB-ENG").await?;
    app.assert_database_count("changes", 3).await;
    app.get("/review")
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.skipped_now.0", "country");
    app.post(format!("/revisions/{}/accept", pending.id))
        .acting_as(&moderator)
        .await
        .assert_redirect_to("/review");
    app.assert_database_count("changes", 3).await;
    app.get(format!("/api/v1/parks/{park}"))
        .await
        .assert_ok()
        .assert_json_path("country", "GB-ENG");
    app.get(format!("/settings?record_id={park}"))
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.revisions.0.state", "accepted")
        .equals("revisions.revisions.0.superseded_fields.0", "country");
    app.get(format!("/api/v1/parks/{park}/revisions"))
        .await
        .assert_ok()
        .assert_json_path("revisions.2.superseded_fields.0", "country");
    app.post(format!("/revisions/{}/reject", pending.id))
        .acting_as(&moderator)
        .form([("reason", "Not applied")])
        .await
        .assert_redirect_to("/review?tab=recent");
    app.get(format!("/api/v1/parks/{park}"))
        .await
        .assert_ok()
        .assert_json_path("country", "GB-ENG");
    app.assert_database_count("changes", 3).await;
    Ok(())
}

#[laravel::test]
async fn withdrawals_are_private_to_their_author_and_rejection_reasons_are_visible(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Author", Role::Contributor).await?;
    let trusted = contributor("Trusted", Role::TrustedContributor).await?;
    let first = create_park(&app, &author, "First Park").await?;
    let second = create_park(&app, &author, "Second Park").await?;
    let withdraw = format!("/revisions/{}/withdraw", first.id);
    app.post(&withdraw)
        .acting_as(&trusted)
        .await
        .assert_status(403);
    app.post(format!("{withdraw}?from=review"))
        .acting_as(&author)
        .await
        .assert_status(403);
    app.post(&withdraw)
        .acting_as(&author)
        .await
        .assert_redirect_to("/settings#your-revisions");
    app.post(format!("/revisions/{}/reject", second.id))
        .acting_as(&trusted)
        .form([("reason", "  Duplicate  ")])
        .await
        .assert_redirect_to("/review");
    app.get("/settings")
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.revisions.0.rejected_reason", "Duplicate")
        .equals("revisions.revisions.1.withdrawn", true);
    app.get("/review?tab=rejected")
        .acting_as(&trusted)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("revisions", 1)
        .equals("revisions.0.rejected_reason", "Duplicate");
    app.get(format!("/review?tab=rejected&after={}", first.id))
        .acting_as(&trusted)
        .await
        .assert_status(400);
    let reviewer = passed("Reviewer", Role::Moderator).await?;
    app.post("/account/delete")
        .acting_as(&trusted)
        .with_session(json!({"signed_in_at": laravel::now().timestamp().as_second()}))
        .await
        .assert_redirect_to("/");
    let anonymised = format!("deleted-{}", &trusted.public_id.to_string()[24..]);
    app.get("/review?tab=rejected")
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.rejected_by", anonymised);
    Ok(())
}

#[laravel::test]
async fn withdrawing_from_review_returns_to_review(app: Application) -> laravel::Result<()> {
    let author = contributor("Reviewer", Role::TrustedContributor).await?;
    let revision = create_park(&app, &author, "Pending Park").await?;
    app.post(format!("/revisions/{}/withdraw?from=review", revision.id))
        .acting_as(&author)
        .await
        .assert_redirect_to("/review");
    assert_eq!(latest(&author).await?.state, RevisionState::Rejected);
    Ok(())
}

#[laravel::test]
async fn rejecting_an_accepted_edit_reverts_it_and_rejecting_creation_removes_the_park(
    app: Application,
) -> laravel::Result<()> {
    let editor = passed("Live", Role::Contributor).await?;
    let newcomer = contributor("Author", Role::Contributor).await?;
    let trusted = contributor("Trusted", Role::TrustedContributor).await?;
    let moderator = contributor("Moderator", Role::Moderator).await?;
    let creation = create_park(&app, &editor, "Park").await?;
    let park = creation.record_id;
    let edit = change_country(&app, &editor, park, "0", "IE").await?;
    let pending = change_country(&app, &newcomer, park, "1", "FR").await?;
    let withdrawn = change_country(&app, &newcomer, park, "1", "DE").await?;
    app.post(format!("/revisions/{}/withdraw", withdrawn.id))
        .acting_as(&newcomer)
        .await
        .assert_redirect_to("/settings#your-revisions");
    app.post(format!("/revisions/{}/reject", edit.id))
        .acting_as(&trusted)
        .form([("reason", "Wrong country")])
        .await
        .assert_redirect_to("/review?tab=recent");
    app.get(format!("/api/v1/parks/{park}"))
        .await
        .assert_ok()
        .assert_json_path("country", "GB-ENG");
    let later = change_country(&app, &editor, park, "2", "DE").await?;
    let reject = format!("/revisions/{}/reject", creation.id);
    app.post(&reject)
        .acting_as(&trusted)
        .form([("reason", "Duplicate")])
        .await
        .assert_status(403);
    app.post(&reject)
        .acting_as(&moderator)
        .form([("reason", "Duplicate")])
        .await
        .assert_redirect_to("/review?tab=recent");
    app.assert_database_count("changes", 5).await;
    app.post(format!("/revisions/{}/reject", later.id))
        .acting_as(&moderator)
        .form([("reason", "After removal")])
        .await
        .assert_status(409);
    app.get(format!("/api/v1/parks/{park}"))
        .await
        .assert_status(410)
        .assert_json_path("error", "This Park was removed.")
        .assert_json_structure(["removed_at"]);
    app.get(format!("/api/v1/parks/{park}/revisions"))
        .await
        .assert_ok()
        .assert_json_count_at("revisions", 5)
        .assert_json_path("revisions.1.withdrawn", true)
        .assert_json_path("revisions.2.withdrawn", false);
    app.get(format!("/parks/{park}"))
        .acting_as(&newcomer)
        .await
        .assert_status(410)
        .assert_inertia()
        .component("Parks/Removed");
    app.post(format!("/revisions/{}/accept", pending.id))
        .acting_as(&moderator)
        .await
        .assert_status(409);
    app.post(&reject)
        .acting_as(&moderator)
        .form([("reason", "Again")])
        .await
        .assert_status(409);
    app.get("/api/v1/parks")
        .await
        .assert_ok()
        .assert_json_count_at("parks", 0);
    app.post(format!("/parks/{park}/country"))
        .acting_as(&editor)
        .form([("country", "FR"), ("version", "2")])
        .await
        .assert_not_found();
    app.get("/review?tab=rejected")
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("revisions", 2);
    app.get("/settings")
        .acting_as(&newcomer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.revisions.1.state", "rejected")
        .equals("revisions.revisions.1.withdrawn", false);
    create_park(&app, &newcomer, "Another Proposal").await?;
    app.get("/review")
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("revisions", 1)
        .equals("revisions.0.rejected", 0)
        .equals("revisions.0.accepted", 0)
        .equals("revisions.0.author_in_review", true);
    Ok(())
}

#[laravel::test]
async fn admin_delete_erases_the_payload_and_keeps_the_original_removal_and_reason(
    app: Application,
) -> laravel::Result<()> {
    let author = passed("Author", Role::Contributor).await?;
    let admin = passed("Admin", Role::Admin).await?;
    let trusted = passed("Trusted", Role::TrustedContributor).await?;
    let creation = create_park(&app, &author, "Named Park").await?;
    let park = creation.record_id;
    let edit = change_country(&app, &author, park, "0", "IE").await?;
    let newcomer = contributor("Newcomer", Role::Contributor).await?;
    let collateral = change_country(&app, &newcomer, park, "1", "FR").await?;
    let withdrawn = change_country(&app, &newcomer, park, "1", "DE").await?;
    app.post(format!("/revisions/{}/withdraw", withdrawn.id))
        .acting_as(&newcomer)
        .await
        .assert_redirect_to("/settings#your-revisions");
    app.command(&format!(
        "delete-park {park} --as Admin --reason {}",
        "x".repeat(501)
    ))
    .await
    .assert_failed();
    app.post(format!("/parks/{park}/delete"))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.command(&format!("delete-park {park} --as Trusted"))
        .await
        .assert_failed();
    app.command(&format!("delete-park {} --as Admin", uuid7()))
        .await
        .assert_failed();
    app.post(format!("/revisions/{}/reject", edit.id))
        .acting_as(&admin)
        .form([("reason", "Erased edit reason")])
        .await
        .assert_redirect_to("/review?tab=recent");
    app.post(format!("/revisions/{}/reject", creation.id))
        .acting_as(&admin)
        .form([("reason", "Old reason")])
        .await
        .assert_redirect_to("/review?tab=recent");
    let before = app.get(format!("/api/v1/parks/{park}")).await.json();
    app.command(&format!("delete-park {park} --as admin --reason Spam"))
        .await
        .assert_successful();
    app.command(&format!("delete-park {park} --as Admin --reason Later"))
        .await
        .assert_successful();
    assert_eq!(
        app.get(format!("/api/v1/parks/{park}")).await.json(),
        before
    );
    let erased = Revision::find(edit.id).await?.unwrap();
    assert!(erased.changes.0.is_empty());
    let public = app.get("/api/v1/contributors/Author/revisions").await;
    public
        .assert_ok()
        .assert_json_path("revisions.0.erased_by", "Admin")
        .assert_json_path("revisions.0.rejected_reason", "Spam")
        .assert_json_path("revisions.0.record.name", Value::Null);
    assert!(!public.text().contains("Named Park"));
    app.get(format!("/api/v1/parks/{park}/revisions"))
        .await
        .assert_ok()
        .assert_json_path("revisions.0.erased_by", "Admin")
        .assert_json_path("revisions.0.record.name", Value::Null);
    app.get("/review?tab=recent")
        .acting_as(&trusted)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("revisions", 0);
    app.get("/review?tab=rejected")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("revisions", 2)
        .equals("revisions.0.erased", true)
        .equals("revisions.0.changes", json!({}))
        .equals("revisions.0.record_name", Value::Null)
        .equals("revisions.0.rejected_reason", "Spam")
        .equals("revisions.1.rejected_reason", "Spam");
    for revision in [collateral, withdrawn] {
        app.get(format!("/review?tab=rejected&after={}", revision.id))
            .acting_as(&admin)
            .await
            .assert_status(400);
    }
    Ok(())
}

#[laravel::test]
async fn removed_history_does_not_reveal_unpublished_names(
    app: Application,
) -> laravel::Result<()> {
    let editor = passed("Editor", Role::Contributor).await?;
    let author = contributor("Author", Role::Contributor).await?;
    let moderator = passed("Moderator", Role::Moderator).await?;
    let creation = create_park(&app, &editor, "Public Name").await?;
    let park = creation.record_id;
    for (name, action) in [
        ("Private Rejection", "reject"),
        ("Private Withdrawal", "withdraw"),
    ] {
        app.post(format!("/parks/{park}/name"))
            .acting_as(&author)
            .form([("version", "0"), ("operation", "rename"), ("name", name)])
            .await
            .assert_redirect_to(format!("/parks/{park}"));
        let revision = latest(&author).await?;
        app.post(format!("/revisions/{}/{action}", revision.id))
            .acting_as(if action == "reject" {
                &moderator
            } else {
                &author
            })
            .await
            .assert_status(302);
    }
    app.post(format!("/revisions/{}/reject", creation.id))
        .acting_as(&moderator)
        .await
        .assert_redirect_to("/review?tab=recent");
    app.get(format!("/api/v1/parks/{park}/revisions"))
        .await
        .assert_ok()
        .assert_json_count_at("revisions", 3)
        .assert_json_path("revisions.0.record.name", Value::Null)
        .assert_json_path("revisions.1.record.name", Value::Null)
        .assert_json_path("revisions.2.record.name", "Public Name");
    Ok(())
}

#[laravel::test]
async fn a_park_removed_between_lookup_and_history_loading_is_not_current(
    app: Application,
) -> laravel::Result<()> {
    use app::http::resources::park::load_current_park_resource;
    use app::models::Park;

    let moderator = passed("Moderator", Role::Moderator).await?;
    let creation = create_park(&app, &moderator, "Public Park").await?;
    let park = creation.record_id;
    let record = Park::find(park).await?.unwrap();
    app.post(format!("/revisions/{}/reject", creation.id))
        .acting_as(&moderator)
        .await
        .assert_redirect_to("/review?tab=recent");

    assert!(load_current_park_resource(record).await?.is_none());
    app.get(format!("/api/v1/parks/{park}"))
        .await
        .assert_status(410);
    app.get(format!("/parks/{park}")).await.assert_status(410);
    Ok(())
}

#[laravel::test]
async fn a_pending_park_with_a_retired_country_cannot_be_accepted(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Author", Role::Contributor).await?;
    let moderator = contributor("Moderator", Role::Moderator).await?;
    let revision = create_park(&app, &author, "Pending Park").await?;
    let mut changes = revision.changes;
    changes.0.get_mut("country").unwrap()["to"] = json!("GB");
    Revision::query()
        .filter(Revision::id.eq(revision.id))
        .update()
        .changes(changes)
        .await?;

    app.post(format!("/revisions/{}/accept", revision.id))
        .acting_as(&moderator)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "errors.revision.0",
            "\"GB\" is recorded as GB-ENG, GB-NIR, GB-SCT or GB-WLS. Resubmit this Revision with a valid country code.",
        );
    assert_eq!(
        Revision::find(revision.id).await?.unwrap().state,
        RevisionState::Pending
    );
    assert!(Park::find(revision.record_id).await?.is_none());
    app.assert_database_empty("changes").await;
    Ok(())
}

#[laravel::test]
async fn rejecting_a_park_country_change_does_not_restore_a_retired_code(
    app: Application,
) -> laravel::Result<()> {
    let author = passed("Author", Role::Contributor).await?;
    let moderator = contributor("Moderator", Role::Moderator).await?;
    let park = create_park(&app, &author, "Existing Park").await?.record_id;
    Park::query()
        .filter(Park::id.eq(park))
        .update()
        .country("GB")
        .await?;
    let correction = change_country(&app, &author, park, "0", "GB-ENG").await?;
    assert_eq!(correction.state, RevisionState::Accepted);

    app.get("/review?tab=recent")
        .acting_as(&moderator)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.id", correction.id.to_string())
        .equals("revisions.0.skipped_now.0", "country");
    app.post(format!("/revisions/{}/reject", correction.id))
        .acting_as(&moderator)
        .form([("reason", "Keep the current country")])
        .await
        .assert_redirect_to("/review?tab=recent");
    let rejected = Revision::find(correction.id).await?.unwrap();
    assert_eq!(rejected.state, RevisionState::Rejected);
    assert_eq!(rejected.kept_fields.0, ["country"]);
    assert_eq!(Park::find(park).await?.unwrap().country, "GB-ENG");
    app.assert_database_count("changes", 2).await;
    Ok(())
}

#[laravel::test]
async fn pending_creations_hold_area_ids_and_admin_accept_applies_them(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Author", Role::Contributor).await?;
    let admin = passed("Admin", Role::Admin).await?;
    app.post("/parks")
        .acting_as(&author)
        .json(json!({
            "name": "Park", "country": "GB-ENG", "areas": [{"name": " "}]
        }))
        .await
        .assert_unprocessable();
    app.assert_database_empty("revisions").await;
    app.post("/parks")
        .acting_as(&author)
        .json(json!({
            "name": "Park", "country": "GB-ENG", "areas": [{"name": "Valley"}]
        }))
        .await
        .assert_redirect_to("/settings?created=pending#your-revisions");
    let revision = latest(&author).await?;
    let park = revision.record_id;
    let changes = serde_json::to_value(revision.changes.0)?;
    let area = &changes["areas"]["added"][0]["id"];
    assert!(area.is_string());
    app.assert_database_empty("areas").await;
    app.post(format!("/revisions/{}/accept", revision.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/review");
    app.get(format!("/api/v1/parks/{park}"))
        .await
        .assert_ok()
        .assert_json_path("areas.0.id", area);
    app.assert_database_count("changes", 1).await;
    Ok(())
}

#[laravel::test]
async fn an_accepted_change_that_was_changed_again_is_kept_on_rejection(
    app: Application,
) -> laravel::Result<()> {
    let author = passed("Author", Role::TrustedContributor).await?;
    let reviewer = passed("Reviewer", Role::Moderator).await?;
    let pending_author = contributor("PendingAuthor", Role::Contributor).await?;
    let park = create_park(&app, &author, "Park").await?.record_id;
    let first = change_country(&app, &author, park, "0", "FR").await?;
    change_country(&app, &author, park, "1", "IE").await?;
    let pending = change_country(&app, &pending_author, park, "2", "DE").await?;
    app.post(format!("/revisions/{}/reject", first.id))
        .acting_as(&pending_author)
        .form([("reason", "")])
        .await
        .assert_status(403);
    app.post(format!("/revisions/{}/reject", first.id))
        .acting_as(&author)
        .form([("reason", "   ")])
        .await
        .assert_redirect_to("/review?tab=recent");
    app.get(format!("/api/v1/parks/{park}"))
        .await
        .assert_ok()
        .assert_json_path("country", "IE");
    app.assert_database_count("changes", 3).await;
    app.get("/review?tab=rejected")
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.kept_fields.0", "country")
        .equals("revisions.0.rejected_reason", Value::Null);
    app.get("/settings")
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.revisions.1.withdrawn", false);
    app.post(format!("/revisions/{}/accept", pending.id))
        .acting_as(&reviewer)
        .await
        .assert_redirect_to("/review");
    app.get(format!("/api/v1/parks/{park}"))
        .await
        .assert_ok()
        .assert_json_path("country", "DE");
    Ok(())
}

async fn change_areas(
    app: &Application,
    author: &User,
    park: Uuid,
    version: &str,
    areas: Value,
) -> laravel::Result<Revision> {
    app.post(format!("/parks/{park}/areas"))
        .acting_as(author)
        .json(json!({ "version": version, "areas": areas }))
        .await
        .assert_redirect_to(format!("/parks/{park}"));
    latest(author).await
}

async fn decide(app: &Application, actor: &User, revision: &Revision, action: &str) {
    app.post(format!("/revisions/{}/{action}", revision.id))
        .acting_as(actor)
        .await
        .assert_redirect_to(if revision.state == RevisionState::Accepted {
            "/review?tab=recent"
        } else {
            "/review"
        });
}

/// The Park's Areas on the public API, by name.
async fn areas_of(app: &Application, park: Uuid) -> Vec<(String, String)> {
    let park = app.get(format!("/api/v1/parks/{park}")).await.json();
    park["areas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|area| {
            (
                area["name"].as_str().unwrap().to_owned(),
                area["id"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

async fn area_names(app: &Application, park: Uuid) -> Vec<String> {
    areas_of(app, park)
        .await
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

#[laravel::test]
async fn two_pending_revisions_adding_different_areas_both_apply(
    app: Application,
) -> laravel::Result<()> {
    let first_author = contributor("First", Role::Contributor).await?;
    let second_author = contributor("Second", Role::Contributor).await?;
    let editor = passed("Editor", Role::Contributor).await?;
    let reviewer = passed("Reviewer", Role::Moderator).await?;
    let park = create_park(&app, &editor, "Park").await?.record_id;
    let valley = json!([{ "name": "Forbidden Valley" }]);
    let forest = json!([{ "name": "Dark Forest" }]);
    let first = change_areas(&app, &first_author, park, "0", valley).await?;
    let second = change_areas(&app, &second_author, park, "0", forest).await?;

    decide(&app, &reviewer, &first, "accept").await;
    app.get("/review")
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.id", second.id.to_string())
        .equals("revisions.0.current.areas.0.name", "Forbidden Valley")
        .has_count("revisions.0.skipped_now", 0);
    decide(&app, &reviewer, &second, "accept").await;

    assert_eq!(
        area_names(&app, park).await,
        ["Dark Forest", "Forbidden Valley"]
    );
    let second = Revision::find(second.id).await?.unwrap();
    assert!(second.superseded_fields.0.is_empty());
    Ok(())
}

#[laravel::test]
async fn accepting_skips_only_the_areas_a_later_revision_changed(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Author", Role::Contributor).await?;
    let editor = passed("Editor", Role::Contributor).await?;
    let reviewer = passed("Reviewer", Role::Moderator).await?;
    let park = create_park(&app, &editor, "Park").await?.record_id;
    let areas = json!([{ "name": "Castle" }, { "name": "Pier" }, { "name": "Woodland" }]);
    change_areas(&app, &editor, park, "0", areas).await?;
    let ids: Vec<_> = areas_of(&app, park)
        .await
        .into_iter()
        .map(|(_, id)| id)
        .collect();
    let [castle, pier, wood] = ids.as_slice() else {
        panic!("expected three Areas")
    };
    // Removes the Castle, renames the other two and adds one
    let pending = change_areas(
        &app,
        &author,
        park,
        "1",
        json!([
            { "id": pier, "name": "New Pier" },
            { "id": wood, "name": "Old Woodland" },
            { "name": "Dark Forest" }
        ]),
    )
    .await?;
    change_areas(
        &app,
        &editor,
        park,
        "1",
        json!([
            { "id": castle, "name": "Fort" },
            { "id": pier, "name": "Harbour" },
            { "id": wood, "name": "Woodland" }
        ]),
    )
    .await?;

    let skipped = [format!("areas.{castle}"), format!("areas.{pier}")];
    app.get("/review")
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.changes.areas.changed.0.id", pier)
        .equals("revisions.0.changes.areas.changed.0.name.from", "Pier")
        .equals("revisions.0.changes.areas.changed.0.name.to", "New Pier")
        .equals("revisions.0.current.areas.0.name", "Fort")
        .equals("revisions.0.skipped_now", json!(skipped));
    decide(&app, &reviewer, &pending, "accept").await;
    assert_eq!(
        area_names(&app, park).await,
        ["Dark Forest", "Fort", "Harbour", "Old Woodland"]
    );
    app.get("/settings")
        .acting_as(&author)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.revisions.0.superseded_fields", json!(skipped));

    // Rejecting it undoes only the Areas it changed
    let accepted = Revision::find(pending.id).await?.unwrap();
    decide(&app, &reviewer, &accepted, "reject").await;
    assert_eq!(
        area_names(&app, park).await,
        ["Fort", "Harbour", "Woodland"]
    );
    let rejected = Revision::find(pending.id).await?.unwrap();
    assert!(rejected.kept_fields.0.is_empty());
    Ok(())
}

#[laravel::test]
async fn an_area_renamed_and_renamed_back_counts_as_changed_since(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Author", Role::Contributor).await?;
    let editor = passed("Editor", Role::Contributor).await?;
    let reviewer = passed("Reviewer", Role::Moderator).await?;
    let park = create_park(&app, &editor, "Park").await?.record_id;
    change_areas(&app, &editor, park, "0", json!([{ "name": "Pier" }])).await?;
    let pier = areas_of(&app, park).await.remove(0).1;
    let renamed = |name: &str| json!([{ "id": pier, "name": name }]);
    let pending = change_areas(&app, &author, park, "1", renamed("New Pier")).await?;
    change_areas(&app, &editor, park, "1", renamed("Harbour")).await?;
    change_areas(&app, &editor, park, "2", renamed("Pier")).await?;
    app.assert_database_count("changes", 4).await;

    decide(&app, &reviewer, &pending, "accept").await;

    assert_eq!(area_names(&app, park).await, ["Pier"]);
    let pending = Revision::find(pending.id).await?.unwrap();
    assert_eq!(pending.superseded_fields.0, [format!("areas.{pier}")]);
    // Every Area was skipped, so the Park didn't change
    app.assert_database_count("changes", 4).await;
    Ok(())
}

#[laravel::test]
async fn rejecting_an_added_area_removes_it_though_another_was_added_later(
    app: Application,
) -> laravel::Result<()> {
    let editor = passed("Editor", Role::Contributor).await?;
    let reviewer = passed("Reviewer", Role::Moderator).await?;
    let park = create_park(&app, &editor, "Park").await?.record_id;
    let added = change_areas(&app, &editor, park, "0", json!([{ "name": "Spam" }])).await?;
    let spam = areas_of(&app, park).await.remove(0).1;
    let both = json!([{ "id": spam, "name": "Spam" }, { "name": "Woodland" }]);
    change_areas(&app, &editor, park, "1", both).await?;

    app.get("/review?tab=recent")
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.1.id", added.id.to_string())
        .has_count("revisions.1.skipped_now", 0);
    decide(&app, &reviewer, &added, "reject").await;

    assert_eq!(area_names(&app, park).await, ["Woodland"]);
    let added = Revision::find(added.id).await?.unwrap();
    assert!(added.kept_fields.0.is_empty());
    Ok(())
}

#[laravel::test]
async fn rejecting_keeps_only_the_areas_a_later_revision_changed(
    app: Application,
) -> laravel::Result<()> {
    let editor = passed("Editor", Role::Contributor).await?;
    let reviewer = passed("Reviewer", Role::Moderator).await?;
    let park = create_park(&app, &editor, "Park").await?.record_id;
    let areas = json!([{ "name": "Pier" }, { "name": "Woodland" }]);
    let added = change_areas(&app, &editor, park, "0", areas).await?;
    let areas = areas_of(&app, park).await;
    let (pier, wood) = (&areas[0].1, &areas[1].1);
    let renamed = json!([{ "id": pier, "name": "Harbour" }, { "id": wood, "name": "Woodland" }]);
    change_areas(&app, &editor, park, "1", renamed).await?;

    let kept = json!([format!("areas.{pier}")]);
    app.get("/review?tab=recent")
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.1.id", added.id.to_string())
        .equals("revisions.1.skipped_now", &kept);
    decide(&app, &reviewer, &added, "reject").await;

    assert_eq!(area_names(&app, park).await, ["Harbour"]);
    app.get("/review?tab=rejected")
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("revisions.0.kept_fields", &kept);
    Ok(())
}

#[laravel::test]
async fn a_skipped_area_does_not_count_as_changed_by_the_revision_that_skipped_it(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Author", Role::Contributor).await?;
    let editor = passed("Editor", Role::Contributor).await?;
    let reviewer = passed("Reviewer", Role::Moderator).await?;
    // Revisions Accepted before Areas were judged one by one name the whole field
    for whole_field in [false, true] {
        let park = create_park(&app, &editor, "Park").await?.record_id;
        change_areas(&app, &editor, park, "0", json!([{ "name": "Pier" }])).await?;
        let pier = areas_of(&app, park).await.remove(0).1;
        let renamed = |name: &str| json!([{ "id": pier, "name": name }]);
        let skipped = change_areas(&app, &author, park, "1", renamed("New Pier")).await?;
        let harbour = change_areas(&app, &editor, park, "1", renamed("Harbour")).await?;
        decide(&app, &reviewer, &skipped, "accept").await;
        if whole_field {
            Revision::query()
                .filter(Revision::id.eq(skipped.id))
                .update()
                .superseded_fields(Json(vec!["areas".to_owned()]))
                .await?;
        }

        decide(&app, &reviewer, &harbour, "reject").await;
        assert_eq!(area_names(&app, park).await, ["Pier"]);

        let skipped = Revision::find(skipped.id).await?.unwrap();
        decide(&app, &reviewer, &skipped, "reject").await;
        assert_eq!(area_names(&app, park).await, ["Pier"]);
        let skipped = Revision::find(skipped.id).await?.unwrap();
        assert!(skipped.kept_fields.0.is_empty());
    }
    Ok(())
}

#[laravel::test]
async fn accepting_the_removal_of_an_area_tagged_since_is_refused_whole(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Author", Role::Contributor).await?;
    let editor = passed("Editor", Role::Contributor).await?;
    let reviewer = passed("Reviewer", Role::Moderator).await?;
    let park = create_park(&app, &editor, "Park").await?.record_id;
    change_areas(&app, &editor, park, "0", json!([{ "name": "Pier" }])).await?;
    let pier = areas_of(&app, park).await.remove(0).1;
    let replaced = json!([{ "name": "Dark Forest" }]);
    let pending = change_areas(&app, &author, park, "1", replaced).await?;
    app.post("/rides")
        .acting_as(&editor)
        .json(json!({
            "park": park.to_string(), "area": pier, "name": "Wave Swinger", "category": "coaster"
        }))
        .await
        .assert_status(302);

    app.post(format!("/revisions/{}/accept", pending.id))
        .acting_as(&reviewer)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "errors.areas.0",
            "Move or remove these records before removing their Area: Pier (Wave Swinger).",
        );

    assert_eq!(area_names(&app, park).await, ["Pier"]);
    let pending = Revision::find(pending.id).await?.unwrap();
    assert_eq!(pending.state, RevisionState::Pending);
    Ok(())
}

#[laravel::test]
async fn rejecting_the_addition_of_an_area_tagged_since_is_refused_whole(
    app: Application,
) -> laravel::Result<()> {
    let editor = passed("Editor", Role::Contributor).await?;
    let reviewer = passed("Reviewer", Role::Moderator).await?;
    let park = create_park(&app, &editor, "Park").await?.record_id;
    let areas = json!([{ "name": "Pier" }, { "name": "Woodland" }]);
    let added = change_areas(&app, &editor, park, "0", areas).await?;
    let before = areas_of(&app, park).await;
    app.post("/rides")
        .acting_as(&editor)
        .json(json!({
            "park": park.to_string(), "area": before[0].1, "name": "Wave Swinger", "category": "coaster"
        }))
        .await
        .assert_status(302);
    let version = Park::find(park).await?.unwrap().version;
    let revisions = Revision::query().count().await?;
    let changes = Change::query().count().await?;

    app.post(format!("/revisions/{}/reject", added.id))
        .acting_as(&reviewer)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "errors.areas.0",
            "Move or remove these records before removing their Area: Pier (Wave Swinger).",
        );

    assert_eq!(areas_of(&app, park).await, before);
    assert_eq!(Park::find(park).await?.unwrap().version, version);
    assert_eq!(Revision::query().count().await?, revisions);
    assert_eq!(Change::query().count().await?, changes);
    let added = Revision::find(added.id).await?.unwrap();
    assert_eq!(added.state, RevisionState::Accepted);
    assert!(added.rejected_at.is_none());
    assert!(added.kept_fields.0.is_empty());
    Ok(())
}

#[laravel::test]
async fn rejecting_pending_requires_trust_and_a_reason_of_at_most_500_characters(
    app: Application,
) -> laravel::Result<()> {
    let author = contributor("Author", Role::Contributor).await?;
    let ordinary = contributor("Ordinary", Role::Contributor).await?;
    let moderator = contributor("Moderator", Role::Moderator).await?;
    let revision = create_park(&app, &author, "Park").await?;
    let reject = format!("/revisions/{}/reject", revision.id);
    app.post(&reject)
        .acting_as(&ordinary)
        .json(json!({}))
        .await
        .assert_status(403);
    app.post(&reject)
        .acting_as(&moderator)
        .json(json!({"reason": "é".repeat(501)}))
        .await
        .assert_unprocessable();
    app.post(&reject)
        .acting_as(&moderator)
        .form([("reason", "é".repeat(500))])
        .await
        .assert_redirect_to("/review");
    app.post(&reject)
        .acting_as(&moderator)
        .json(json!({}))
        .await
        .assert_status(409);
    Ok(())
}
