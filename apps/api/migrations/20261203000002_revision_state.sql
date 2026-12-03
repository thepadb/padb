-- A Revision's review state, worked out in one place from when it was Accepted and Rejected, so every query reads and
-- filters the same. A Rejected Revision may have been Accepted first. See ADR 0012
ALTER TABLE revision ADD COLUMN state text NOT NULL GENERATED ALWAYS AS (
    CASE
        WHEN rejected_at IS NOT NULL THEN 'rejected'
        WHEN accepted_at IS NOT NULL THEN 'accepted'
        ELSE 'pending'
    END
) STORED;

-- A Contributor's own Revisions, newest first
CREATE INDEX revision_contributor_idx ON revision (contributor_id, id);
