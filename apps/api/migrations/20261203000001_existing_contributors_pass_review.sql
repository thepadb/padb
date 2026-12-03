-- Saves by a Contributor in review become Pending. Sign-ups have been closed, so every Contributor so far is the
-- maintainer, whose saves must keep going live. See ADR 0013
UPDATE contributor SET review_passed_at = now() WHERE review_passed_at IS NULL;
