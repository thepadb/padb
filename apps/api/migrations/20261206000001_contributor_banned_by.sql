-- Who banned an account, so Moderators and Admins can see it. See ADR 0013

ALTER TABLE contributor ADD COLUMN banned_by uuid REFERENCES contributor (id);

-- Bans before now were made from the command line, which bans as the system Contributor
UPDATE contributor SET banned_by = '00000000-0000-7000-8000-000000000001' WHERE banned_at IS NOT NULL;

ALTER TABLE contributor
    ADD CONSTRAINT contributor_banned_together CHECK ((banned_at IS NULL) = (banned_by IS NULL));
