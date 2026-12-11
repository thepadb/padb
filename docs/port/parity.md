# Parity checklist

Every test in the current app at `a9e6cfc`, the freeze commit. A slice ports the tests it covers one for one (as Laravel Rust HTTP, Vitest or Playwright tests) and ticks them here. The port is complete when every box is ticked or struck through with a reason. Generated; delete with `apps/` at Finalise.

## API (Rust) (334)

### `apps/api/tests/admin.rs`

* [x] setting_a_role_changes_a_contributors_role (Rust `tests/moderation.rs` runs the moderation commands as the system Contributor.)
* [x] setting_a_role_records_the_system_contributor_and_when (Rust `tests/moderation.rs` runs the moderation commands as the system Contributor.)
* [x] setting_the_role_they_have_changes_nothing (Rust `tests/moderation.rs` runs the moderation commands as the system Contributor.)
* [x] setting_an_unknown_role_changes_nothing (Rust `tests/moderation.rs` runs the moderation commands as the system Contributor.)
* [x] a_ban_refuses_the_next_write_until_unbanned (Rust `tests/moderation.rs` runs the moderation commands as the system Contributor.)
* [x] promoting_makes_the_next_save_go_live (Rust `tests/moderation.rs`: `promote` passes them; the HTTP Promote test checks the next save goes live.)
* [x] banning_twice_keeps_the_first_ban (Rust `tests/moderation.rs` runs the moderation commands as the system Contributor.)
* [x] a_ban_from_the_command_line_is_by_the_system_contributor (Rust `tests/moderation.rs` runs the moderation commands as the system Contributor.)
* [x] banning_again_keeps_who_first_banned_them (Rust `tests/moderation.rs` runs the moderation commands as the system Contributor.)
* [x] an_unknown_username_is_a_clear_error (Rust `tests/moderation.rs` runs the moderation commands as the system Contributor.)
* ~~an_unknown_command_lists_the_commands~~ (Laravel registers command help; the `tests/park_saves.rs` binary test checks `delete-park` is listed.)
* [x] set_role_offers_every_role (Rust `tests/moderation.rs` runs the moderation commands as the system Contributor.)
* [x] the_binary_runs_each_command (Playwright `e2e/moderation.spec.ts` runs the real binary for `set-role`, `ban` and `unban`; Rust `tests/moderation.rs` runs every moderation command.)

### `apps/api/tests/auth_schema_access.rs`

* ~~the_api_role_cannot_read_the_auth_schema~~ (Better Auth only; there is no separate auth schema.)

### `apps/api/tests/banned_by_migration.rs`

* ~~bans_made_before_it_are_by_the_system_contributor~~ (Legacy data migration only; the new schema starts with no bans, and the `users_ban` constraint needs who made each.)
* [x] a_ban_always_says_who_made_it (Rust `tests/moderation.rs` checks the `users_ban` constraint.)

### `apps/api/tests/bans.rs`

* [x] a_moderators_ban_refuses_the_next_save_until_unbanned (Rust `tests/moderation.rs`.)
* [x] a_moderator_bans_only_contributors_and_trusted_contributors (Rust `tests/moderation.rs`.)
* [x] an_admin_bans_anyone_but_themselves (Rust `tests/moderation.rs`.)
* [x] nobody_bans_or_unbans_themselves (Rust `tests/moderation.rs`.)
* [x] only_moderators_and_admins_ban_or_unban (Rust `tests/moderation.rs`.)
* [x] a_banned_moderator_or_admin_bans_no_one (Rust `tests/moderation.rs`.)
* [x] banning_again_or_unbanning_the_unbanned_changes_nothing (Rust `tests/moderation.rs`.)
* [x] banning_no_one_is_not_found (Rust `tests/moderation.rs`.)
* [x] moderators_and_admins_read_who_banned_an_account_and_when (Rust `tests/moderation.rs`.)
* [x] moderation_says_whether_you_may_ban_them (Rust `tests/moderation.rs`.)
* [x] only_moderators_and_admins_read_moderation (Rust `tests/moderation.rs`.)
* [x] the_public_router_neither_bans_nor_says_who_is_banned (Rust `tests/moderation.rs`.)

### `apps/api/tests/contributor_constraints.rs`

* [x] terms_accepted_at_and_terms_version_are_set_together (PostgreSQL constraint test.)
* [x] usernames_are_unique_ignoring_case (PostgreSQL constraint test.)

### `apps/api/tests/contributor_profiles.rs`

* [x] a_profile_gives_the_username_when_they_joined_and_their_role
* [x] a_username_is_found_in_any_case_and_answered_as_chosen
* [x] an_unknown_username_is_not_found_on_both_routes
* [x] never_says_whether_the_account_is_banned (HTTP checks the exact public fields; setting a ban remains with Moderation, #173.)
* [x] the_system_contributors_profile_answers_like_any_other
* [x] a_deleted_account_answers_under_its_anonymised_username_with_its_revisions
* [x] lists_their_revisions_newest_first_across_records_in_the_shared_shape
* [x] pages_by_cursor_and_stays_the_same_while_revisions_land
* [x] lists_revisions_of_public_records_only (Review, #172: adds Pending creations, Pending edits and Withdrawals.) (Rust HTTP: a public Park's Pending edit is listed, unlike a never-public creation.)
* [x] erased_revisions_show_nothing_erased (Review, #172) (Rust HTTP: the profile history retains the Admin and reason, but not the erased name.)
* [x] refuses_what_it_cannot_read_as_json
* ~~is_not_on_the_internal_router~~ (No private API router in Laravel Rust.)

### `apps/api/tests/contributors.rs`

* [x] onboarding_creates_the_callers_contributor (HTTP Onboarding flow.)
* ~~me_is_not_found_before_onboarding~~ (Private API only; the session viewer has no username before Onboarding.)
* [x] a_second_contributor_for_the_same_person_is_refused (HTTP Onboarding flow.)
* [x] broken_usernames_are_refused (Rust username rule test.)
* [x] usernames_at_the_edges_of_the_rules_are_accepted (Rust username rule test.)
* [x] reserved_usernames_are_refused (Rust username rule test.)
* [x] a_taken_username_is_refused (Rust HTTP test.)
* [x] a_username_taken_in_another_case_is_refused (Rust HTTP test.)
* [x] a_username_keeps_the_case_typed (Rust HTTP viewer assertion.)
* [x] terms_that_are_not_current_are_refused (Rust HTTP test.)
* [x] a_contributor_can_change_their_username (Rust Settings HTTP test.)
* [x] a_contributor_can_change_only_the_case_of_their_username (Rust Settings HTTP test.)
* [x] a_rename_refuses_broken_and_reserved_usernames (Rust Settings HTTP test.)
* [x] a_rename_refuses_a_username_taken_in_any_case (Rust Settings HTTP test.)
* [x] a_rename_needs_an_onboarded_contributor (Rust Settings HTTP test.)
* [x] a_contributor_on_old_terms_cannot_rename (Rust Settings HTTP test.)
* [x] a_banned_contributor_cannot_rename (Rust `tests/moderation.rs`.)
* [x] a_rename_without_a_token_is_refused (Rust Settings HTTP test rejects a missing Laravel session.)
* [x] a_rename_shows_on_old_revisions_and_writes_none (Contributor profiles HTTP test.)
* ~~requests_without_a_token_are_refused~~ (Better Auth bearer tokens replaced by Laravel sessions.)
* ~~bad_tokens_are_refused~~ (Better Auth bearer tokens replaced by Laravel sessions.)
* ~~a_contributor_who_never_accepted_terms_can_finish_onboarding~~ (Legacy data migration only; the new schema has no pre-Onboarding Contributor rows.)
* [x] once_the_terms_change_a_contributor_on_the_old_ones_cannot_save (HTTP test.)
* [x] accepting_the_current_terms_lets_a_contributor_save_again (HTTP and Playwright tests.)
* [x] accepting_terms_that_are_not_current_is_refused (HTTP test.)
* [x] accepting_terms_needs_an_onboarded_contributor (HTTP test.)
* [x] accepting_terms_without_a_token_is_refused (HTTP test, without a Laravel session.)
* [x] a_banned_contributor_cannot_accept_terms (Rust `tests/moderation.rs`.)
* [x] deleting_your_account_anonymises_your_contributor (Rust Settings HTTP test.)
* [x] a_deleted_contributors_revisions_stay_under_the_deleted_username (Contributor profiles HTTP test.)
* [x] a_deleted_contributors_old_token_cannot_write (Rust Settings HTTP test rejects an invalidated Laravel session.)
* ~~deleting_again_or_with_no_contributor_succeeds~~ (Anonymisation is transactional and invalidates the session; Welcome can delete before Onboarding.)
* [x] any_contributor_can_delete_their_account (Rust Settings HTTP test; there is no Contributor role gate.)
* [x] deleting_leaves_other_contributors_alone (Rust Settings HTTP test.)
* [x] deleting_without_a_token_is_refused (Rust Settings HTTP test rejects an invalidated Laravel session.)

### `apps/api/tests/delete.rs`

Owned by Review (#172), which ports Admin Park erasure. Not account deletion.

* [x] deleting_a_park_removes_it_and_erases_its_revisions (Playwright runs the real `delete-park` binary and checks the Rejected card has no payload; Rust also checks stored payloads.)
* [x] review_lists_leave_out_erased_pending_and_accepted_revisions (Rust HTTP: erased Pending creation leaves Pending; erased Accepted edit leaves Recent.)
* [x] deleting_a_removed_park_keeps_its_removal (Laravel Rust coverage in `tests/review.rs`.)
* [x] deleting_a_pending_park_rejects_it (Rust HTTP: CLI erases a Pending creation, which becomes Rejected and stays non-public.)
* [x] deleting_twice_keeps_the_first_erasure (Rust HTTP: a repeat CLI Delete leaves the first reason and removal.)
* [x] only_admins_delete (Laravel Rust coverage in `tests/review.rs`.)
* [x] a_reason_is_kept_on_the_creation (Laravel Rust coverage in `tests/review.rs`.)
* [x] a_reason_too_long_or_misplaced_is_refused (Rust CLI rejects a reason longer than 500 characters; Laravel parses the reason flag.)
* [x] a_banned_admin_is_refused (Rust `tests/moderation.rs` runs `delete-park` as a banned Admin.)
* [x] an_unknown_park_is_refused (Laravel Rust coverage in `tests/review.rs`.)
* [x] there_is_no_http_route_for_delete (Rust HTTP checks the apparent deletion path returns 404.)
* [x] the_binary_deletes (Playwright invokes the actual `delete-park` binary.)

### `apps/api/tests/health.rs`

* [x] public_router_answers_health_check (public API, `/api/v1/health`)
* ~~internal_router_answers_health_check~~ (no Internal API; the application's health check is at `/health`)
* [x] unknown_routes_are_not_found (API and web 404s)

### `apps/api/tests/jwks.rs`

* ~~keys_are_fetched_once_and_kept~~ (Better Auth only; Laravel sessions do not fetch JWT signing keys.)
* ~~unfetchable_keys_make_the_api_unavailable~~ (Better Auth only; the public API does not depend on JWT signing keys.)

### `apps/api/tests/leaving_review.rs`

Automatic passing and Review queue standing belong to #172. Manual Promote, Demote and moderation views remain with Moderation (#173).

* [x] a_contributor_passes_review_on_the_accept_that_reaches_the_threshold (Rust HTTP checks standing after each Acceptance.)
* [x] rejections_by_others_cancel_accepts (Rust HTTP needs an extra Acceptance to offset a Rejection.)
* [x] withdrawn_revisions_count_for_neither_side (Rust HTTP reaches the threshold despite a Withdrawal.)
* [x] revisions_pending_when_a_contributor_passes_stay_pending (Rust HTTP checks an outstanding Pending Revision after passing.)
* [x] a_later_rejection_does_not_demote_a_contributor (Rust HTTP checks standing and a subsequent live save after Rejection.)
* [x] changing_the_threshold_changes_no_one_s_standing (Rust HTTP checks a Contributor with existing Accepted work still saves as Pending at a lowered threshold until the next Acceptance.)
* [x] the_threshold_defaults_to_ten (Rust HTTP checks the default threshold against net Accepted Revisions.)
* [x] a_moderator_or_admin_promotes_a_contributor_whose_pending_revisions_stay_pending (Rust `tests/moderation.rs`.)
* [x] promoting_again_keeps_when_they_first_passed (Rust `tests/moderation.rs`.)
* [x] a_moderator_or_admin_demotes_a_contributor (Rust `tests/moderation.rs`.)
* [x] a_demoted_contributor_passes_again_on_reaching_the_threshold (Rust `tests/moderation.rs`.)
* [x] only_moderators_and_admins_promote_or_demote (Rust `tests/moderation.rs`.)
* [x] promoting_or_demoting_no_one_is_not_found (Rust `tests/moderation.rs`.)
* [x] the_queue_says_whether_each_contributor_is_in_review (Rust HTTP checks standing before and after passing.)
* [x] moderation_says_whether_a_contributor_is_in_review (Rust `tests/moderation.rs`.)

### `apps/api/tests/my_revisions.rs`

* [x] lists_only_the_callers_revisions_newest_first (Rust Settings HTTP filter test.)
* [x] shows_each_state_with_its_reason_and_superseded_fields (Rust Settings HTTP assertions for Pending, Accepted, superseded and Rejected with reason.)
* [x] filters_by_record_and_by_state (Rust Settings HTTP filter test.)
* [x] pages_by_cursor (Rust Settings HTTP follows a cursor with both filters preserved.)
* ~~refuses_what_it_cannot_read~~ (The private API's adjustable limit and JSON errors are gone; the Settings HTTP test verifies invalid state, record and cursor filters return 400.)
* ~~needs_an_onboarded_contributor~~ (No private API; Settings is also used before Onboarding and simply does not list Revisions until the account is a Contributor.)

### `apps/api/tests/name_constraints.rs`

* [x] blank_park_names_are_refused
* [x] blank_names_are_refused_in_name_history
* [x] blank_area_names_are_refused

### `apps/api/tests/name_history_migration.rs`

* ~~appends_the_current_name_undated_where_it_is_missing~~ (data migration: fresh schema)
* ~~records_each_change_as_a_revision_and_a_change~~ (data migration: fresh schema)
* ~~running_it_again_changes_nothing~~ (data migration: fresh schema)

### `apps/api/tests/openapi.rs`

* [x] spec_lists_only_public_routes
* ~~internal_spec_lists_only_internal_routes~~ (no Internal API; writes go through Inertia web routes, ADR 0014)
* ~~internal_spec_says_contributor_routes_need_a_token~~ (no Internal API or bearer tokens; web routes use Laravel Rust session auth, ADR 0013)
* ~~internal_spec_describes_what_a_save_sends~~ (no Internal API; page props and saves are typed by `laravel-rust-typegen`, ADR 0025)
* ~~neither_port_serves_the_internal_spec~~ (single app with one public OpenAPI document)
* [x] docs_page_is_served
* ~~internal_router_serves_no_docs~~ (no separate internal router)

### `apps/api/tests/park_revisions.rs`

Review (#172) adds state, Rejection, Removal and erasure to Park history.

* [x] lists_a_parks_revisions_newest_first_pending_ones_too (Accepted saves in `tests/park_saves.rs`; Pending history in `tests/review.rs`.)
* [x] pages_by_cursor_and_stays_the_same_while_revisions_land
* [x] withdrawn_only_when_its_author_rejected_it_while_pending (Rust HTTP checks explicit withdrawal in Park history and own Accepted rejection in Settings.)
* [x] not_withdrawn_when_rejected_with_its_record (Rust HTTP checks public Park history after Removal.)
* [x] shows_fields_superseded_on_accepting (Rust HTTP checks the shared Park Revision response.)
* [x] a_removed_parks_history_still_answers (Rust HTTP requests Park history after the creation's Rejection.)
* [x] a_deleted_parks_history_shows_who_erased_it_and_nothing_erased (Rust HTTP checks the eraser, missing name and stored empty payload.)
* [x] an_id_never_public_is_not_found (Unknown IDs in the Park save suite; Pending and erased never-public creations in `tests/review.rs`.)
* [x] refuses_what_it_cannot_read_as_json
* ~~is_not_on_the_internal_router~~ (no internal router, ADR 0014)

### `apps/api/tests/parks.rs`

* [x] created_park_is_readable_with_no_resort
* [x] unknown_park_is_not_found
* [x] malformed_park_id_is_a_client_error
* [x] creating_a_park_writes_one_accepted_revision_by_the_caller_and_one_change
* [x] nothing_is_written_when_the_park_fails
* [x] nothing_is_written_when_the_revision_fails
* [x] nothing_is_written_when_the_change_fails
* [x] blank_names_are_refused
* [x] invalid_country_codes_are_refused
* [x] unknown_fields_are_refused
* [x] refusals_say_what_is_wrong_in_plain_words (field-local errors in HTTP and browser tests)
* [x] names_are_saved_as_entered (including surrounding whitespace in the system CLI test)
* [x] write_routes_are_not_reachable_on_the_public_router (public `/api/v1` has only GET routes and uses the read-only role)

### `apps/api/tests/parks_areas.rs`

* [x] created_areas_get_uuidv7_ids_and_are_readable
* [x] a_park_saved_without_areas_has_none
* [x] areas_are_listed_by_name
* [x] an_area_keeps_its_id_when_renamed
* [x] areas_can_be_added_and_removed_in_one_save
* [x] sending_no_areas_removes_them_all
* [x] leaving_out_areas_keeps_them
* [x] blank_area_names_are_refused
* [x] an_area_id_belonging_to_another_park_is_refused
* [x] an_unknown_area_id_is_refused
* [x] an_area_sent_twice_is_refused
* [x] the_creation_revision_lists_added_areas_by_id
* [x] the_revision_lists_added_removed_and_changed_areas_by_id
* [x] saving_the_same_areas_changes_nothing
* [x] a_failed_area_save_writes_nothing
* [x] parks_are_listed_with_their_areas

### `apps/api/tests/parks_authors.rs`

* ~~saves_without_a_token_are_unauthorised~~ (no bearer token; web routes use Laravel Rust session auth)
* ~~saves_with_a_bad_token_are_unauthorised~~ (no bearer token; web routes use Laravel Rust session auth)
* [x] someone_with_no_contributor_is_forbidden (web route redirects to Welcome)
* [x] a_contributor_who_never_accepted_terms_is_forbidden (web route redirects to Welcome)
* [x] a_contributor_on_old_terms_is_forbidden (refusal tested; interactive acceptance is #170)
* [x] a_banned_contributor_is_forbidden (Rust `tests/moderation.rs`.)
* ~~no_token_saves_as_the_system_contributor~~ (no bearer token or internal write API)
* [x] saves_are_recorded_against_the_callers_contributor
* ~~no_internal_route_accepts_a_request_without_a_token~~ (no internal router, ADR 0014)
* [x] the_system_contributor_saves_from_the_command_line
* [x] the_command_line_creates_many_parks_at_once
* [x] many_parks_are_saved_until_one_is_refused
* [x] the_command_line_explains_what_it_refuses (unknown commands list the Park commands inline)

### `apps/api/tests/parks_list.rs`

* [x] no_parks_is_an_empty_last_page
* [x] parks_are_listed_as_they_are_read_one_by_one
* [x] paging_forwards_visits_every_park_once
* [x] a_full_last_page_has_no_next_cursor
* [x] pages_hold_50_parks_by_default
* [x] a_park_created_while_paging_is_visited_once
* [x] country_filter_lists_only_parks_in_that_country
* [x] country_with_no_parks_is_an_empty_list
* [x] invalid_cursors_are_refused
* [x] invalid_limits_are_refused
* [x] invalid_countries_are_refused
* [x] repeated_parameters_are_refused
* [x] the_largest_limit_is_allowed
* [x] docs_state_the_enforced_limits

### `apps/api/tests/parks_name_history.rs`

* [x] name_history_is_returned_in_the_saved_order_even_when_dates_are_not
* [x] partial_dates_are_returned_unpadded_or_null_when_unknown
* [x] a_left_out_date_is_unknown
* [x] the_name_is_the_last_entry_of_the_name_history
* [x] a_rename_adds_an_entry_and_changes_the_name
* [x] correcting_the_last_entry_corrects_the_name
* [x] an_empty_or_missing_name_history_is_refused_on_create
* [x] a_name_sent_on_its_own_is_refused
* [x] creating_returns_the_name_history_as_read (redirected Park page matches the public read)
* [x] name_history_and_status_history_are_saved_together
* [x] inserting_an_entry_in_the_middle_renumbers_it
* [x] name_history_cannot_be_emptied
* [x] leaving_name_history_out_of_an_update_keeps_it
* [x] parks_are_listed_with_their_name_history
* [x] creating_records_every_entry_as_added
* [x] the_revision_lists_added_removed_and_changed_entries
* [x] sending_the_same_name_history_changes_nothing
* [x] blank_names_are_refused
* [x] unreadable_name_history_is_refused
* [x] nothing_is_written_when_the_name_history_fails

### `apps/api/tests/parks_pending.rs`

* [x] a_creation_in_review_writes_only_its_revision (Laravel Rust coverage in `tests/review.rs`.)
* [x] a_pending_creation_holds_its_park_and_area_ids_which_are_not_found (Rust HTTP verifies a Pending creation is not found and later publishes the same Area ID.)
* [x] an_update_in_review_leaves_the_public_park_and_list_as_they_were (Rust HTTP asserts the Park sheet, list and Change Feed did not change.)
* [x] a_pending_update_holds_its_changes_against_the_accepted_park (Laravel Rust coverage in `tests/review.rs`.)
* [x] a_pending_save_is_validated_in_full (Rust HTTP rejects an invalid Area on a Pending creation before writing a Revision.)
* [x] saves_by_contributors_past_review_and_the_system_go_live (Rust Review fixtures for passed Contributors and `tests/park_saves.rs` for system CLI writes.)

### `apps/api/tests/parks_status_history.rs`

* [x] status_history_is_returned_in_the_saved_order_even_when_dates_are_not
* [x] partial_dates_are_returned_unpadded_or_null_when_unknown
* [x] a_left_out_date_is_unknown
* [x] a_park_created_without_status_history_has_none
* [x] creating_returns_the_status_history_as_read (redirected Park page matches the public read)
* [x] inserting_an_entry_in_the_middle_renumbers_it
* [x] removing_an_entry_from_the_middle_records_only_that_entry
* [x] status_history_can_be_emptied
* [x] leaving_status_history_out_of_an_update_keeps_it
* [x] parks_are_listed_with_their_status_history
* [x] creating_records_every_entry_as_added
* [x] creating_without_status_history_records_none
* [x] the_revision_lists_added_removed_and_changed_entries
* [x] sending_the_same_status_history_changes_nothing
* [x] unreadable_status_history_is_refused
* [x] malformed_partial_dates_are_refused
* [x] leap_days_are_partial_dates
* [x] nothing_is_written_when_the_status_history_fails

### `apps/api/tests/parks_update.rs`

* [x] updated_park_is_readable
* [x] updating_an_unknown_park_is_not_found
* [x] updating_writes_one_revision_of_only_the_changed_fields_and_one_change
* [x] revision_holds_every_changed_field
* [x] a_save_that_changes_nothing_is_refused
* [x] null_fields_are_refused (Name and Country update forms and combined CLI updates)
* [x] blank_names_are_refused (Name update form)
* [x] invalid_country_codes_are_refused (Country update form)
* [x] nothing_is_written_when_the_park_fails
* [x] nothing_is_written_when_the_revision_fails
* [x] nothing_is_written_when_the_change_fails
* [x] updates_are_not_reachable_on_the_public_router
* [x] unknown_fields_are_refused (both update forms and combined CLI updates)

### `apps/api/tests/partial_date_constraints.rs`

* [x] canonical_partial_dates_are_stored
* [x] non_canonical_partial_dates_are_refused
* [x] negative_positions_are_refused

### `apps/api/tests/recent.rs`

* [x] lists_accepted_revisions_newest_accepted_first (Rust Review tab HTTP test.)
* [x] shows_fields_superseded_when_accepted (Rust HTTP checks stored superseded fields in Settings.)
* [x] pages_newest_first (Rust Review tab HTTP test.)
* [x] is_for_trusted_contributors_and_above (Rust Review tab HTTP test.)
* [x] refuses_a_cursor_that_isnt_an_accepted_revision (Rust HTTP refuses a Pending Revision and an unknown ID as Recent cursors.)
* [x] says_whose_contributor_has_no_account (Rust `tests/moderation.rs`: Review cards offer Promote and Demote only on an onboarded account, as `can_promote` and `can_demote`.)

### `apps/api/tests/reject.rs`

* [x] rejecting_an_accepted_revision_sets_its_fields_back_and_writes_a_change (Laravel Rust coverage in `tests/review.rs`.)
* [x] rejecting_an_accepted_revision_leaves_fields_changed_since (Laravel Rust coverage in `tests/review.rs`.)
* [x] fields_superseded_when_accepted_are_not_set_back (Rust HTTP verifies rejecting a fully superseded edit changes neither its Country nor the Change Feed.)
* [x] a_revision_whose_every_field_changed_since_is_rejected_changing_nothing (Rust HTTP checks the unchanged Country and Change Feed count when the only field was kept.)
* [x] only_trusted_contributors_and_above_reject_accepted_revisions_their_own_too (Rust HTTP denies a Contributor and lets a Trusted Contributor reject their own Accepted edit.)
* [x] concurrent_rejections_of_an_accepted_revision_set_it_back_once (Playwright submits two Rejections with independent HTTP requests and checks the final Country.)
* [x] fields_a_rejection_left_as_they_are_dont_count_as_changed_since (Rust HTTP accepts a Pending Country edit after a prior Rejection omitted Country.)
* [x] rejecting_ones_own_accepted_revision_is_not_withdrawing_it (Laravel Rust coverage in `tests/review.rs`.)

### `apps/api/tests/rejected.rs`

* [x] lists_rejected_revisions_newest_rejected_first (Rust Review tab HTTP test.)
* [x] shows_fields_kept_when_rejected (Laravel Rust coverage in `tests/review.rs`.)
* [x] leaves_out_withdrawals (Laravel Rust coverage in `tests/review.rs`.)
* [x] pages_newest_first (Rust Review tab HTTP test.)
* [x] lists_erased_revisions_with_the_deletes_reason (Laravel Rust coverage in `tests/review.rs`.)
* [x] names_a_deleted_rejecter_as_deleted (Rust HTTP checks the Rejected tab uses the rejecter's anonymised username after account deletion.)
* [x] is_for_trusted_contributors_and_above (Rust Review tab HTTP test.)
* [x] refuses_a_cursor_that_isnt_a_listed_rejected_revision (Rust HTTP rejects Pending, withdrawn and unknown cursors for the Rejected tab.)
* ~~names_every_state_when_refusing_another~~ (No private API or state error body; Laravel Review validates the tab and cursor with HTTP 400.)

### `apps/api/tests/removed.rs`

* [x] rejecting_an_accepted_creation_removes_the_park_and_writes_a_change (Rust HTTP checks Gone and counts the Removal's Change Feed entry.)
* [x] only_moderators_and_admins_reject_an_accepted_creation (Rust HTTP denies Trusted and allows Moderator and Admin.)
* [x] a_removed_park_answers_410_with_when_it_was_removed (Laravel Rust coverage in `tests/review.rs`.)
* [x] an_id_never_public_answers_404 (Laravel Rust coverage in `tests/review.rs`.)
* [x] removed_parks_are_not_listed (Laravel Rust coverage in `tests/review.rs`.)
* [x] a_removed_park_is_not_updated (Laravel Rust coverage in `tests/review.rs`.)
* [x] a_pending_revision_of_a_removed_park_is_not_accepted (Laravel Rust coverage in `tests/review.rs`.)
* [x] removing_a_park_rejects_its_pending_revisions (Laravel Rust coverage in `tests/review.rs`.)
* [x] pending_revisions_rejected_with_a_removal_dont_count_against_their_contributors (Rust HTTP checks the next card's counts after Withdrawal and Removal.)
* [x] a_later_revision_of_a_removed_park_is_not_rejected (Rust HTTP sees a conflict rejecting a later Accepted edit after Removal.)
* [x] a_removed_creation_is_not_rejected_again (Laravel Rust coverage in `tests/review.rs`.)
* [x] the_public_spec_describes_the_410 (Rust `tests/openapi.rs` checks the published response.)
* [x] an_accept_racing_a_removal_finds_its_revision_rejected (Rust HTTP concurrency test holds the Park row while Removal and Accept compete.)

### `apps/api/tests/removed_pending_migration.rs`

* ~~rejects_pending_revisions_of_removed_parks_as_at_their_removal~~ (Legacy data migration; the Laravel Rust app rejects Pending Revisions in the removal transaction.)

### `apps/api/tests/review.rs`

* [x] the_queue_lists_pending_revisions_oldest_first_with_all_a_reviewer_needs (Rust Review tab HTTP paging plus Playwright Pending comparison.)
* [x] the_queue_says_which_fields_accepting_would_skip (Laravel Rust coverage in `tests/review.rs`.)
* [x] the_queue_shows_list_changes_entry_by_entry (Rust HTTP checks individual Area change and current Area values.)
* [x] the_queue_counts_each_contributors_accepted_and_rejected_revisions (Rust HTTP checks positive totals and exclusion of withdrawals and collateral rejections.)
* [x] the_queue_pages_oldest_first (Rust Review tab HTTP test.)
* [x] the_queue_is_for_trusted_contributors_and_above (Laravel Rust coverage in `tests/review.rs`.)
* [x] the_queue_needs_a_state_it_knows (Rust HTTP rejects an invalid tab.)
* [x] accepting_applies_the_revision_and_writes_a_change (Rust HTTP checks the accepted Area and one Change Feed row.)
* [x] admins_accept_too (Laravel Rust coverage in `tests/review.rs`.)
* [x] fields_changed_since_are_superseded_and_left_alone (Laravel Rust coverage in `tests/review.rs`.)
* [x] a_list_changed_anywhere_since_is_superseded_whole (Rust HTTP changes one Area then verifies Acceptance skips a proposal modifying another Area.)
* [x] a_revision_with_every_field_superseded_is_accepted_changing_nothing (Rust HTTP checks unchanged Country and Change Feed count.)
* [x] accepting_a_pending_creation_makes_the_park_with_its_ids (Laravel Rust coverage in `tests/review.rs`.)
* [x] nobody_accepts_their_own_revision (Laravel Rust coverage in `tests/review.rs`.)
* [x] only_moderators_and_admins_accept (Laravel Rust coverage in `tests/review.rs`.)
* [x] only_pending_revisions_are_accepted (Laravel Rust coverage in `tests/review.rs`.)
* [x] concurrent_accepts_apply_once (Playwright sends parallel Accept forms and checks one success and one conflict.)
* [x] an_accepted_revision_shows_as_accepted_to_its_author_with_superseded_fields (Laravel Rust coverage in `tests/review.rs`.)
* ~~your_contributor_says_your_role~~ (No private self-profile endpoint; Laravel derives permissions directly from the signed-in user's role.)
* [x] a_trusted_contributor_rejects_a_pending_revision_with_a_reason (Laravel Rust coverage in `tests/review.rs`.)
* [x] a_contributor_withdraws_their_own_pending_revision (Laravel Rust coverage in `tests/review.rs`.)
* [x] moderators_and_admins_reject_too (Rust HTTP, including Admin Removal and Moderator Rejection.)
* [x] only_trusted_contributors_and_above_reject_others_revisions (Laravel Rust coverage in `tests/review.rs`.)
* [x] a_rejected_revision_is_not_rejected_again (Laravel Rust coverage in `tests/review.rs`.)
* [x] a_concurrent_accept_and_reject_leave_it_rejected_and_the_park_as_it_was (Playwright races Accept and Reject via HTTP and checks the result and public Country.)
* [x] a_blank_reason_is_no_reason (Laravel Rust coverage in `tests/review.rs`.)
* [x] a_reason_is_at_most_500_characters (Laravel Rust coverage in `tests/review.rs`.)

### `apps/api/tests/review_passed_migration.rs`

* ~~passes_every_contributor_in_review_and_keeps_when_others_passed~~ (Legacy data migration; the Laravel Rust migration initialises standing for existing onboarded Contributors.)

### `apps/api/tests/revision_review_states.rs`

* [x] allowed_states_are_stored (Rust HTTP and database tests cover Pending, automatic and reviewed acceptance, rejection, erasure and transition metadata.)
* [x] other_states_are_refused (Rust PostgreSQL constraint test.)
* [x] each_revision_has_its_state (Rust HTTP exercises the generated state.)

### `apps/api/tests/role_changed_migration.rs`

* [x] a_role_change_always_says_who_made_it (Rust `tests/moderation.rs` checks the `users_role_change` constraint.)

### `apps/api/tests/roles.rs`

* [x] an_admin_changes_anyones_role_recording_who_and_when (Rust `tests/moderation.rs`.)
* [x] only_an_admin_changes_roles (Rust `tests/moderation.rs`.)
* [x] nobody_changes_their_own_role (Rust `tests/moderation.rs`.)
* [x] a_banned_admin_changes_no_role (Rust `tests/moderation.rs`.)
* [x] an_unknown_role_is_a_json_bad_request (Rust `tests/moderation.rs`: a form post, so a plain 400 rather than JSON.)
* [x] an_unknown_username_is_not_found (Rust `tests/moderation.rs`.)
* [x] setting_the_role_they_have_changes_nothing (Rust `tests/moderation.rs`.)
* [x] a_new_role_takes_effect_on_the_next_request (Rust `tests/moderation.rs`.)
* [x] moderation_says_who_last_changed_a_role_and_when (Rust `tests/moderation.rs`.)
* [x] moderation_says_whether_you_may_change_their_role (Rust `tests/moderation.rs`.)
* [x] the_public_router_changes_no_role (Rust `tests/moderation.rs`.)

## API unit tests (Rust, in src) (11)

### `apps/api/src/contributor.rs`

* [x] usernames_follow_the_rules (Rust username rule test.)
* ~~the_websites_check_reserves_the_same_names~~ (One server-side validator replaces the duplicated client and API checks.)

### `apps/api/src/country.rs`

* [x] codes_are_sorted_and_unique

### `apps/api/src/lib.rs`

* ~~the_website_shows_the_current_terms~~ (no separate website and API terms versions to keep in sync)
* ~~the_website_asks_for_the_internal_api_audience~~ (no Better Auth JWT bridge)

### `apps/api/src/partial_date.rs`

* [x] stored_dates_read_back_as_saved

### `apps/api/src/revision.rs`

* [x] history_changes_read_back_as_written
* [x] a_history_change_applied_to_its_from_gives_its_to
* [x] a_history_change_reverted_from_its_to_gives_its_from
* [x] a_history_change_does_not_revert_a_history_it_does_not_fit
* [x] a_history_change_does_not_apply_to_a_history_it_does_not_fit

## Website units (Vitest) (123)

### `apps/website/src/lib/contributors.test.ts`

* [x] names no role for a Contributor, as everyone is one (#171)
* [x] says the day they joined, in UTC, so the server and the browser agree (#171)
* [x] says the day they were banned, in UTC, so the server and the browser agree (Vitest `resources/js/lib/contributors.test.ts`.)
* [x] says the day their role was last changed, in UTC, so the server and the browser agree (Vitest `resources/js/lib/contributors.test.ts`.)

### `apps/website/src/lib/country.test.ts`

* [x] accepts an officially assigned code
* [x] refuses codes the API refuses
* [x] holds every officially assigned code once
* [x] runs in order of English name, as people look for them
* [x] is the country's English name
* [x] never depends on the runtime's locale data
* [x] is the country's flag emoji, from its code's regional indicators

### `apps/website/src/lib/email-limit.test.ts`

* [x] allows up to `max` emails to an address within the window (Rust HTTP quota test.)
* [x] counts each address on its own (Rust HTTP quota test with a second address.)
* [x] counts an address the same in any case (Rust HTTP quota test.)
* [x] allows again once the earliest email leaves the window (Rust HTTP test advances the clock beyond the window.)
* [x] doesn't count a refused email (Rust HTTP test sends again after the window.)

### `apps/website/src/lib/fresh-session.test.ts`

* [x] is true for a session made within the fresh age (Rust session check.)
* [x] is false for one made the fresh age ago or longer (Rust session check.)
* ~~is always true when the fresh age is 0, as Better Auth reads it~~ (Laravel always requires a sign-in less than a day old.)

### `apps/website/src/lib/park-save.test.ts`

Status, Areas and whole-history editing cases are covered by the Park sections HTTP and browser tests (#169).

* ~~puts a blank name beside the name, saying how to fix it~~ (moved to HTTP and browser tests)
* ~~puts a missing or unknown country beside the Country~~ (moved to HTTP and browser tests)
* [x] puts a Status History error beside the Status or its date (Rust HTTP)
* [x] puts a blank Area name beside that Area, and the Areas (Rust HTTP)
* [x] puts a blank name in the Name History beside its entry (Rust HTTP)
* [x] gives other refusals of the whole Name History to the name (Rust HTTP)
* ~~gives anything not about one fact as a failure~~ (Inertia renders the server's form-level `save` error; stale and unchanged saves covered in HTTP tests)
* ~~passes on why a Contributor may not save~~ (Inertia form errors; terms refusal covered in HTTP tests, bans are #173)
* [x] marks a refusal for old contributor terms, so the terms can be asked for (HTTP and Playwright tests.)
* ~~asks to sign in again when the token is refused~~ (no bearer tokens; session redirects tested in Playwright)
* ~~never shows a server error’s text~~ (server errors use the Laravel error response instead of client-side write-API mapping)
* ~~adds a new entry after the others~~ (moved to HTTP and browser tests)
* ~~corrects the last entry when fixing a mistake~~ (moved to HTTP and browser tests)
* ~~leaves the history it was given alone~~ (draft history is no longer changed by the client)
* [x] gives the history to save when every entry has a Status (Rust HTTP)
* [x] asks for a Status beside each entry without one, and beside the Status (Rust HTTP)

### `apps/website/src/lib/partial-date-draft.test.ts`

* [x] starts from a Partial Date at its own precision
* [x] starts empty from anything that is not a Partial Date
* [x] never pads a year to a full date, and keeps four digits
* [x] asks for the next part down until a day is chosen
* [x] choosing another day replaces the day
* [x] choosing the chosen day again removes it
* [x] clears to no date
* [x] undoes each change in turn, back to where it started
* [x] undoes a removal
* [x] has nothing to undo until something changes
* [x] is the year picked
* [x] is the year before it was removed or cleared
* [x] is undefined if no year was ever picked

### `apps/website/src/lib/partial-date.test.ts`

* [x] does not read years below 100 as 19xx
* [x] gives back what is not a Partial Date as it is, rather than an invented date
* [x] ignores a day without a month
* [x] names a month in full or short, in English

### `apps/website/src/lib/passkey-messages.test.ts`

* [x] says the passkey is already added when the authenticator holds one for this account
* [x] says nothing was added when the browser or the person cancels
* [x] asks them to sign in again when the session is too old to add one
* [x] says too many tries when rate limited
* [x] says something went wrong otherwise
* [x] says a passkey on no account is not one of ours, as after it is removed
* [x] says signing in did not finish when cancelled in the browser
* [x] says too many tries when rate limited
* [x] says when a passkey was added, as en-GB writes it

### `apps/website/src/lib/placeholder.test.ts`

* [x] is a hue from 0 to 359
* [x] is the same every time for a name, so the page never changes colour
* [x] differs between names

### `apps/website/src/lib/preview.test.ts`

* [x] shows every child when there are 3 or fewer, with none more
* [x] shows the first 3 and counts the rest
* [x] shows nothing when there are no children

### `apps/website/src/lib/redirect.test.ts`

* [x] keeps a path on this site, with its query (HTTP Onboarding and magic-link flows.)

### `apps/website/src/lib/review.test.ts`

* ~~counts Accepted and Rejected Revisions~~ (Moved from a client calculation to the Laravel HTTP Review resource; the React card renders the server counts.)
* [x] gives each changed value's before, proposed and current, in the sheet's order, by their names (Vitest Review field order and labels.)
* [x] gives history changes entry by entry, with the history as it is now and whether Accepting would skip it (Vitest Review history comparison and Rust HTTP skipped fields.)
* [x] gives Areas by name, and Name History with when each name was first used (Vitest `review.test.ts`.)
* [x] has nothing current for a creation, whose record has no current values yet (Vitest `review.test.ts`.)
* ~~takes whether a field changed since from the API, which knows of a value changed and changed back~~ (Moved to the Rust Review HTTP test that changes Country back and still finds it skipped.)
* ~~takes whether Rejecting would leave a field from those kept, and those never applied as Superseded~~ (No private API response or frontend preview calculator; the Laravel Review resource supplies the skipped fields directly.)
* ~~takes whether a field was left from those kept when Rejected, and those never applied as Superseded~~ (The Rust Review HTTP tests read the stored kept and superseded fields; React renders the fields returned by Laravel.)
* ~~is true only when every field a Revision changes would be skipped~~ (No frontend boolean or special all-skipped mode; Rust HTTP coverage verifies a fully superseded Accept leaves the Park and Change Feed unchanged.)

### `apps/website/src/lib/revisions.test.ts`

Pending, acceptance, superseded fields and rejection/removal/erasure messages remain with Review (#172); record labels used in profile history remain with Contributor profiles (#171).

* ~~names a Rejection by its own author "Withdrawn"~~ (Moved to Playwright in the Settings withdrawal flow.)
* ~~says nothing with nothing Pending~~ (No client-side Pending notice calculator; the Park page shows the notice only for a positive count from Laravel.)
* ~~counts the changes awaiting review, so a second save changes what it says~~ (Moved to Playwright, which saves twice and checks the Park's pending notice.)
* ~~says nothing when every field was applied~~ (No separate helper; the views render the server's superseded fields only when non-empty.)
* ~~names the fields not applied, as the sheet names them~~ (Shared Review field labels replace the old string helper; Vitest covers comparison field names.)
* ~~shows a field it doesn’t know as the API names it~~ (No private API field translation; the Settings rendering uses the unchanged field name as a fallback.)
* ~~says nothing when every field was set back~~ (The dedicated legacy sentence was replaced by per-field annotations and no annotation when the server returns no kept fields.)
* ~~names the fields left as they are, as the sheet names them~~ (Moved to Laravel HTTP coverage of kept fields, with per-field annotations in Review.)
* ~~says the day it was Accepted, in UTC~~ (Review uses `dayOf`, the same UTC formatter used by `savedOn`; no separate acceptance formatter.)
* [x] says the day it was saved, in UTC, so the server and the browser agree
* ~~says the day, in UTC, to follow who did something~~ (Review uses the shared UTC date formatter next to the reviewer link; no separate formatting helper.)
* [x] names its record as it is now (the Revision API supplies the current name; covered in `tests/park_saves.rs`)
* ~~says the record was removed when it has no name~~ (Review uses a Removed Park label and Park HTTP coverage verifies the dedicated Removed page.)
* ~~says the record was deleted once its content is erased~~ (Moved to the Playwright Admin Delete card test.)

### `apps/website/src/lib/source-code.test.ts`

* [x] links to the commit it was built from

### `apps/website/src/lib/status.test.ts`

* [x] gives no line without a Status History
* [x] says since when it first operated
* [x] takes the first of several operating entries in a row
* [x] drops the date when the first operating entry has none
* [x] gives the reopening at its own precision
* [x] dates the reopening from its latest operating entry
* [x] ignores time not operating before it first operated
* [x] drops the reopening date when it has none
* [x] drops the original opening when it has no date
* [x] drops its date when it has none
* [x] takes the first opening, even after a reopening
* [x] drops its date when it has none
* [x] drops the opening when it has no date
* [x] gives a final Status without "since" or an opening
* [x] drops its date when it has none

### `apps/website/src/lib/username.test.ts`

* [x] takes 3 to 30 of A-Z, a-z, 0-9, _ and - (Rust username rule test.)
* [x] says when it is too short or too long (Rust username rule test.)
* [x] says when it has other characters (Rust username rule test.)
* [x] refuses reserved names (Rust username rule test.)

### `apps/website/src/lib/viewer.test.ts`

* [x] is the username once they have onboarded (Rust HTTP viewer assertion.)
* [x] is null before they onboard (Rust HTTP viewer assertion.)
* ~~is undefined when the internal API can't say, so no page sends them to the welcome page for it~~ (Private API only; the viewer is loaded directly from the Laravel session.)
* [x] is true only for a Contributor who accepted another version than `current` (HTTP test.)
* [x] is false before Onboarding (HTTP test; there is no private API fallback.)
* [x] lets only someone onboarded edit (Park sheet controls and Welcome redirects in Playwright)
* [x] asks only an onboarded Contributor on old terms to accept the current ones (HTTP and Playwright tests.)
* [x] is the username's first letter, capitalised (Vitest.)
* [x] falls back to the email before onboarding, or when the API cannot say (Vitest for pre-Onboarding; no private API fallback remains.)
* [x] keeps a character outside the BMP whole (Vitest.)
* ~~let Trusted Contributors and above review, and only Moderators and Admins Accept (#172)~~ (Moved to Review role gating in `tests/review.rs` and Playwright.)
* ~~are false signed out, before onboarding, or when the internal API can't say (#172)~~ (Permissions are read from the Laravel session; there is no failed private self-profile request to simulate.)

## Pages (Playwright + axe) (207)

### `apps/website/e2e/accounts.spec.ts`

* [x] signing up sends a verification email (HTTP test and Mailpit browser flow.) Unlike Better Auth, the link asks the email owner to choose a new password before verifying and signing in; the sign-up password is refused afterwards.
* [x] you can't sign in until you've verified your email (HTTP test.)
* [x] your first sign-in leads to the welcome page, where choosing a username finishes onboarding (HTTP Onboarding flow.)
* [x] until you onboard, pages lead to the welcome page, which returns you there (HTTP Onboarding flow.) Emailed links can show the account switch confirmation before Onboarding.
* [x] the welcome page says what is wrong beside each field (Playwright.)
* [x] once onboarded, you can sign out and sign in again with your password, skipping the welcome page (Playwright.)
* [x] a wrong password is refused without saying which part was wrong (Rust HTTP test exercises the generic credential failure.)
* [x] repeated failed sign-ins are rate limited (Rust HTTP test.)
* [x] the link signs you in, returning you where you started (HTTP test.) Unlike Better Auth, sign-in and verification links require confirmation before replacing another account's session.
* [x] a link works once (HTTP test.)
* [x] an address with no account gets no email, and no account is made (Rust HTTP test checks the generic response and no extra email.)
* [x] asking for links is rate limited (Rust HTTP test.)
* [x] an address is sent at most 5 links an hour, however many places ask (Rust HTTP test with distinct IP addresses and mixed case.)
* [x] the emailed link lets you choose a new password; the old one stops working (HTTP test.)
* [x] a reset link works once (HTTP test.)
* [x] an address with no account gets no email (Rust HTTP test.)
* [x] asking for resets is rate limited (Rust HTTP test.)
* [x] an address is sent at most 3 resets an hour, however many places ask (Rust HTTP test with distinct IP addresses and mixed case.)
* [x] the form says what is wrong beside each field (Playwright accessible descriptions.)
* [x] the sign-up page says so, with no form (HTTP Inertia prop test.)
* [x] signing up is refused: no account is made and no email sent (HTTP test checks rejection before form handling.)
* [x] ${path} passes axe (Playwright for the account routes, including the password reset form.)
* [x] the header and the welcome page pass axe when signed in (Playwright.)
* [x] the welcome page never scrolls sideways (Playwright, 320px.)
* [x] a long email shortens to fit the account menu, keeping Sign out in reach (Playwright, 320px.)

### `apps/website/e2e/bans.spec.ts`

* [x] a Contributor banned while signed in is told so when they save, and saves again once unbanned (Playwright `e2e/moderation.spec.ts`.)
* [x] a Moderator bans from a profile, after confirming, refusing the next save, then unbans (Playwright `e2e/moderation.spec.ts`.)
* [x] a reader and a plain Contributor see no ban and no controls (Playwright `e2e/moderation.spec.ts`.)
* [x] a Moderator sees a Moderator’s or Admin’s ban but can’t change it, nor their own (Playwright `e2e/moderation.spec.ts`.)
* [x] an Admin bans a Moderator from their profile (Playwright `e2e/moderation.spec.ts`.)
* [x] a profile’s Moderation and its Ban dialog pass axe (Playwright `e2e/moderation.spec.ts`.)

### `apps/website/e2e/browse-tree.spec.ts`

* [x] shows on ${path} with the first page of Parks from the server
* [x] "Load more" appends the next page
* [x] highlights the Park being viewed, and keeps loaded Parks as you move between them
* [x] shows and highlights a Park beyond the loaded pages, by ID alone, once
* [x] keeps a Park beyond the loaded pages once as more load
* [x] says when Parks could not be loaded, and tries again
* [x] can be used with a keyboard
* [x] keeps the Parks it has loaded when the screen narrows to Browse
* [x] keeps the Parks Browse has loaded when the screen widens to the tree
* [x] moves focus in Browse to the first Park of the last page, as "Load more" goes
* [x] is hidden on narrow screens, leaving the sheet the full width
* [x] passes axe in ${colorScheme}, with a Park highlighted

### `apps/website/e2e/components.spec.ts`

* [x] the terms dialog opens from its button, and accepting or Cancel closes it, focus back on the button
* [x] Ban asks first in an alert dialog, then shows the ban and Unban (Playwright `e2e/components.spec.ts`.)
* [x] Role raises at once, but asks first in an alert dialog before lowering, focus back on the select (Playwright `e2e/components.spec.ts`.)
* [x] Promote changes the standing at once, but Demote asks first in an alert dialog (Playwright `e2e/components.spec.ts`.)
* [x] sits inside the shell and shows each component (generic components)
* [x] the dropdown menu opens by keyboard, moves with the arrows, and Escape gives focus back
* [x] tabs move with the arrows, each showing its own panel
* [x] a checkbox is named by its label, and ticked by clicking either
* [x] a field is described by its description
* [x] the country combobox filters as you type
* [x] the country combobox works with only a keyboard
* [x] the select chooses a Status by keyboard
* [x] errors show on their fields, linked for assistive technology
* [x] is labelled and described by its field
* [x] saves a year
* [x] saves a month
* [x] saves a day, which the form submits
* [x] opens on the saved date, and keeps it when closed without saving
* [x] clicking a trail part removes it and anything finer
* [x] Clear empties it, and saving that leaves no date
* [x] Undo steps back through every change, a Clear included
* [x] the year grid zooms out to decades and back
* [x] reaches back to year 1 and no further
* [x] stays the same size at every level
* [x] works with only a keyboard
* [x] opens on hover with the placeholder, name, status line, 3 children and how many more
* [x] lists every child with none more when there are 3 or fewer
* [x] hides the child list when there are no children
* [x] shows a Ride's facts in place of children
* [x] Escape closes it after hovering
* [x] opens when the link is focused by keyboard, and Escape closes it
* [x] tapping opens no card
* [x] tapping follows the link
* [x] passes axe with the Partial Date picker open in ${colorScheme}
* [x] passes axe with a Preview Card open in ${colorScheme}
* [x] passes axe in ${colorScheme} (generic components)
* [x] passes axe with errors shown in ${colorScheme}
* [ ] passes axe with the delete dialog open, refusing, in ${colorScheme}
* [x] passes axe with the terms dialog open in ${colorScheme}
* [x] passes axe with the combobox open in ${colorScheme}

### `apps/website/e2e/contributor-profiles.spec.ts`

* [x] a profile shows the username, when they joined and their Revisions, each linking to its record
* [x] "Load more" brings a profile’s next page of Revisions
* [x] a profile names a role above Contributor
* [x] an unknown username shows the not found page
* [x] authors in a Park’s history link to their profiles
* [x] usernames in the review queue link to their profiles (Review, #172) (Playwright Review card author link.)
* ~~Your Revisions links to your own profile (Review, #172)~~ (Your Revisions lives in Settings; the account menu is the supported path to Your profile, covered by the adjacent Playwright case.)
* [x] the account menu links to your own profile
* [x] a profile with a role and Revisions passes axe
* [x] the account menu with Your profile passes axe

### `apps/website/e2e/mobile.spec.ts`

* [x] hides the tree, and the bottom nav offers Browse and Parks
* [x] Browse opens the tree full-screen
* [x] Browse closes with Escape, giving focus back
* [x] Browse closes by touch
* [x] Browse closes when the screen widens past the tree breakpoint
* [x] choosing a Park in Browse opens it and closes Browse
* [x] choosing the Park being viewed in Browse closes Browse
* [x] never scrolls sideways (all current pages; account/review pages join with their slices)
* [x] has touch targets of at least 44px (all current pages; account/review pages join with their slices)
* [x] passes axe in ${colorScheme} (all current pages; account/review pages join with their slices)
* [x] the skip link is a 44px touch target once focused
* [x] the Browse view has touch targets of at least 44px
* [x] passes axe with Browse open in ${colorScheme}

### `apps/website/e2e/park-editing.spec.ts`

* [x] a Contributor past review creates a Park and lands on its page (Playwright editor has passed Review.)
* [x] a blank name and a missing Country show errors beside them
* [x] "It was renamed" adds a Name History entry, prefilled with the current name
* [x] "Fix a mistake" corrects the last Name History entry
* [x] a blank name shows its error beside the name, and saves nothing
* [x] changing the country updates the sheet in place
* [x] signed-out visitors see no pencils or New Park, and /parks/new goes to sign-in and back
* [x] someone who has not onboarded is sent to the welcome page from /parks/new
* [x] passes axe with a fact being edited
* [x] passes axe fixing a mistake in the name
* [x] passes axe on /parks/new, with its errors showing

### `apps/website/e2e/park-history.spec.ts`

* [x] a Park’s sheet lists its Revisions, newest first, with who, when, state and any reason (Playwright history and Rust Review HTTP states.)
* [x] the Revisions section passes axe

### `apps/website/e2e/park-sections-editing.spec.ts`

* [x] "The Status changed" adds a Status History entry and updates the status line
* [x] "Fix the current one" replaces the last Status History entry
* [x] Areas can be added, renamed and removed, and keep their IDs across saves
* [x] Status History entries can be added, reordered, changed and removed
* [x] Name History entries can be added, reordered, changed and removed, and the name follows the last
* [x] a Partial Date picked as a year, a month or a day shows at that precision after saving
* [x] the last name in the Name History can’t be removed
* [x] blank Area and Name History names show errors beside them
* [x] reordering works with only a keyboard
* [x] passes axe with each section being edited

### `apps/website/e2e/parks-list.spec.ts`

* [x] sits inside the shell and shows each Park as a card with its initials and name
* [x] narrows the list to a country, kept in the URL
* [x] filters without JavaScript, through the server
* [x] says when a country has no Parks
* [x] shows every country for a country it does not know
* [x] "Load more" appends the next page, then goes
* [x] starts again from the first page when the country changes
* [x] says when more Parks could not be loaded, and tries again
* [x] passes axe in ${colorScheme} on ${path}

### `apps/website/e2e/parks.spec.ts`

* [x] sits inside the shell, with its record on the sheet
* [x] shows breadcrumbs, the placeholder, the name, then each section, in that order
* [x] shows Partial Dates at their own precision, unpadded, in the order saved
* [x] says under the name what the Park is now and since when
* [x] says when a Park has nothing recorded yet
* [x] is not found inside the shell when the Park does not exist
* [x] passes axe in ${colorScheme} for the ${which} Park

### `apps/website/e2e/passkeys.spec.ts`

* [x] a passkey added in settings is listed, and signs you in
* [x] signing in with a passkey goes back where you were
* [x] a removed passkey no longer signs you in
* [x] the same passkey cannot be added twice
* [x] sign-up offers no passkey, and none can be added without signing in
* [x] settings with a passkey passes axe in ${colorScheme}

### `apps/website/e2e/pending-revisions.spec.ts`

* [x] a save in review says it awaits review, on the sheet, and changes nothing anyone sees (Playwright `e2e/review.spec.ts`.)
* [x] a Park created in review waits in Your Revisions (Playwright `e2e/review.spec.ts`.)
* [x] a Contributor withdraws a Pending Revision from Your Revisions (Playwright `e2e/review.spec.ts`.)
* [x] Your Revisions shows each save, newest first, with its state (Playwright `e2e/review.spec.ts`.)
* [x] the sheet notice and Your Revisions pass axe (Playwright in light and dark.)

### `apps/website/e2e/review-standing.spec.ts`

* [x] a Moderator promotes a Contributor from their profile, whose next save goes live, then Demotes them, whose next is Pending (Playwright `e2e/moderation.spec.ts`.)
* [x] an Admin sees Promote on a profile in review, but not on their own; a reader and a Contributor see neither (Playwright `e2e/moderation.spec.ts`.)
* [x] a profile’s Demote dialog passes axe (Playwright `e2e/moderation.spec.ts`.)

### `apps/website/e2e/review.spec.ts`

* [x] Review is linked only for Trusted Contributors and above, who see Pending Revisions without Accept (Playwright covers the ordinary Contributor's hidden link, Moderator link, and Trusted Contributor's missing Accept control.)
* ~~a Moderator sees an edit before, proposed and now, and Accepts it, skipping a field changed since~~ (Moved to the Rust skipped-fields HTTP test and the Vitest comparison; Playwright covers the Review comparison layout.)
* [x] Accepting a new Park makes it public (Playwright `e2e/review.spec.ts`.)
* [x] a Trusted Contributor Rejects a Pending Revision with a reason, which its author sees (Playwright `e2e/review.spec.ts`.)
* ~~a Moderator can’t Accept their own Revision, but can Withdraw it~~ (Moved to the Rust role and ownership assertions and Playwright withdrawal flow.)
* ~~the Recent tab lists Accepted edits, and Rejecting one sets it back~~ (Moved to Rust HTTP Review ordering and accepted edit rollback.)
* [x] a Moderator Rejecting an Accepted creation removes the Park, whose page says so (Playwright `e2e/review.spec.ts`.)
* ~~removing a Park Rejects its Pending Revisions with it, leaving none to review~~ (Moved to Rust HTTP Removal test; the Playwright flow checks the Removed Park page.)
* ~~Rejecting an Accepted edit leaves a field changed since~~ (Moved to the Rust HTTP kept-fields case.)
* ~~a Moderator Rejects then Demotes a Contributor from Recent, so their next save is Pending~~ (Review drops a Rejected card from Recent (#172), taking Demote with it; Demote is on the card before Rejecting and on the profile after. Asked on #184 whether to keep the card.)
* [x] a Moderator isn’t offered Demote on their own Revision (Playwright `e2e/moderation.spec.ts`.)
* [x] a Revision Accepted from Pending shows on Recent, ready to Reject (Playwright `e2e/review.spec.ts`.)
* [x] a Moderator promotes a Contributor, whose Pending Revisions stay Pending while their next save goes live (Playwright `e2e/moderation.spec.ts`.)
* [x] a Moderator isn’t offered Promote on their own Revision (Playwright `e2e/moderation.spec.ts`.)
* [x] the Rejected tab lists Rejections, by whom, when and why, offering nothing to do (Playwright checks the Rejected card and reason, with no action controls.)
* [x] a Park Deleted by an Admin is on the Rejected tab as Deleted, with its reason and no changes (Playwright Admin Delete using the real CLI.)
* [x] the Pending, Recent and Rejected tabs pass axe and never scroll sideways (Playwright checks all three tabs with axe and a 320px viewport.)

### `apps/website/e2e/roles.spec.ts`

* [x] an Admin makes a Contributor a Moderator, who moderates from their next request, then back again (Playwright `e2e/moderation.spec.ts`.)
* [x] a Moderator sees who changed a role but no role select, and an Admin none on their own profile (Playwright `e2e/moderation.spec.ts`.)
* [x] a profile’s role select and its lowering dialog pass axe (Playwright `e2e/moderation.spec.ts`.)

### `apps/website/e2e/settings.spec.ts`

* [x] the account menu shows your avatar's initial, username and email, then Your profile, Settings and Sign out (Accounts browser coverage.)
* [x] before onboarding, the account menu offers only Sign out (Accounts browser coverage.)
* [x] settings shows your username, and changing it shows the new one
* [x] a broken or taken username is refused beside the field (Browser field association and Rust HTTP tests.)
* [x] changing your password: the new one signs in, the old one stops working
* [x] sign out everywhere ends every session, in other browsers too
* [x] deleting your account explains what happens first, and Cancel keeps it
* [x] deleting your account signs you out everywhere, and its email no longer signs in (Browser and Rust HTTP tests.)
* [x] a session made over a day ago must sign in again before deleting, then can (Rust HTTP test.)
* [x] before onboarding, the welcome page deletes your account
* ~~part way through a deletion, the welcome page deletes your account~~ (No partial deletion state in the Laravel transaction.)
* [x] signed out, settings sends you to sign in, then back
* [x] before onboarding, settings sends you to the welcome page
* [x] the open account menu passes axe in ${colorScheme}
* [x] settings passes axe in ${colorScheme}
* [x] the delete dialog passes axe in ${colorScheme}
* [x] settings never scrolls sideways, and its targets are 44px

### `apps/website/e2e/shell.spec.ts`

* [x] sits inside the shell
* [x] passes axe in ${colorScheme}
* [x] the not found page answers 404 and leads home
* [x] the theme follows the operating system
* [x] the skip link moves focus to the sheet

### `apps/website/e2e/terms.spec.ts`

* [x] opening /parks/new on old terms asks for the new ones, then returns to it
* [x] a pencil on a Park's sheet on old terms asks for the new ones in place, then opens its editor
* [x] cancelling the terms leaves the sheet as it was, and asks again next time
* [x] a save refused for terms that changed since the page loaded asks for them, then saves the edit as it was
* [x] a username change on old terms asks for the new ones, then changes it
* [x] someone on the current terms is never asked for them
* [x] asking for the new terms passes axe
