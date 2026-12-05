-- Pending Revisions of records Removed before Removing Rejected them are Rejected with them now, as at their Removal and
-- by whoever Removed them, so none is left in the queue. Changes only Pending ones, so running it again changes nothing.
-- See ADR 0012
UPDATE revision r
SET rejected_by = creation.rejected_by, rejected_at = creation.rejected_at, rejected_with_record = true
FROM (
    SELECT DISTINCT ON (record_type, record_id) record_type, record_id, accepted_at, rejected_by, rejected_at
    FROM revision
    ORDER BY record_type, record_id, id
) creation
WHERE r.state = 'pending' AND creation.record_type = r.record_type AND creation.record_id = r.record_id
    AND creation.accepted_at IS NOT NULL AND creation.rejected_at IS NOT NULL;
