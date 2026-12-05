-- Whether a Pending Revision was Rejected with its record's Removal. Additive (ADR 0017). See ADR 0012
ALTER TABLE revision ADD COLUMN rejected_with_record boolean NOT NULL DEFAULT false;
ALTER TABLE revision ADD CONSTRAINT revision_rejected_with_record_while_pending CHECK (
    NOT rejected_with_record OR (rejected_at IS NOT NULL AND accepted_at IS NULL)
);

-- Whether it's a Rejection that counts against its Contributor. Never null, so a Rejection with no rejecter breaks
-- revision_rejection_complete rather than this. See ADR 0013
ALTER TABLE revision ADD COLUMN counts_against_contributor boolean NOT NULL GENERATED ALWAYS AS (
    rejected_at IS NOT NULL
        AND NOT (accepted_at IS NULL AND (rejected_by IS NOT DISTINCT FROM contributor_id OR rejected_with_record))
) STORED;
