-- Who last changed an account's role and when, so Moderators and Admins can see it; only the latest change is kept.
-- See ADR 0013

ALTER TABLE contributor
    ADD COLUMN role_changed_at timestamptz,
    ADD COLUMN role_changed_by uuid REFERENCES contributor (id);

-- Roles set before now have no record of when, so are left unrecorded rather than given a made-up time

ALTER TABLE contributor
    ADD CONSTRAINT contributor_role_changed_together CHECK ((role_changed_at IS NULL) = (role_changed_by IS NULL));
