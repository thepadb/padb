-- Onboarding: a Contributor chooses a username and accepts the contributor terms. See ADR 0013

ALTER TABLE contributor
    ADD COLUMN terms_accepted_at timestamptz,
    -- The version of the terms accepted, e.g. '2026-12-01'
    ADD COLUMN terms_version text,
    -- Null together only for the system Contributor and any made before onboarding existed
    ADD CONSTRAINT contributor_terms_accepted_together
        CHECK ((terms_accepted_at IS NULL) = (terms_version IS NULL));

-- Unique ignoring case, so no one can pass as someone else by changing case alone
CREATE UNIQUE INDEX contributor_username_lower_key ON contributor (lower(username));
ALTER TABLE contributor DROP CONSTRAINT contributor_username_key;
