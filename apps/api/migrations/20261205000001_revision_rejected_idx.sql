-- Recent Rejected Revisions, most recently Rejected first, for reviewers. Additive (ADR 0017). See ADR 0012
CREATE INDEX revision_rejected_idx ON revision (rejected_at DESC, id DESC) WHERE state = 'rejected';
