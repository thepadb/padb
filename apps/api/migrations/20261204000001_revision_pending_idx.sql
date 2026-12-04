-- The review queue: Pending Revisions, oldest first. See ADR 0012
CREATE INDEX revision_pending_idx ON revision (id) WHERE state = 'pending';
