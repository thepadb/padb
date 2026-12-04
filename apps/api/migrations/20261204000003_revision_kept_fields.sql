-- The fields Rejecting an Accepted Revision left as they were, as changed since, so they don't count as changed by the
-- Rejection. Additive (ADR 0017). See ADR 0012
ALTER TABLE revision ADD COLUMN kept_fields text[] NOT NULL DEFAULT '{}';
ALTER TABLE revision ADD CONSTRAINT revision_kept_needs_rejection_of_accepted CHECK (
    cardinality(kept_fields) = 0 OR (accepted_at IS NOT NULL AND rejected_at IS NOT NULL)
);
