-- Recent Accepted Revisions, most recently Accepted first, for reviewers. See ADR 0012
CREATE INDEX revision_accepted_idx ON revision (accepted_at DESC, id DESC) WHERE state = 'accepted';
