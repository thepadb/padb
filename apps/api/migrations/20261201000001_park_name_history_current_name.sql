-- Name History ends with the current name: append it, undated, to each Park whose last entry is not already it.
-- Saved as the system Contributor, with a Revision and a Change Feed entry, as any save is. See ADR 0011, ADR 0012 and ADR 0018

CREATE TEMPORARY TABLE appended ON COMMIT DROP AS
SELECT park.id AS park_id, park.name, coalesce(last.position + 1, 0) AS position
FROM park
LEFT JOIN LATERAL (
    SELECT position, name FROM park_name_history
    WHERE park_name_history.park_id = park.id
    ORDER BY position DESC LIMIT 1
) AS last ON true
WHERE last.name IS DISTINCT FROM park.name;

INSERT INTO park_name_history (park_id, position, name)
SELECT park_id, position, name FROM appended;

-- Accepted automatically (`accepted_by` null), as the system Contributor's saves are. See ADR 0012
INSERT INTO revision (record_type, record_id, contributor_id, schema_version, changes, accepted_at)
-- The system Contributor (`ContributorId::SYSTEM`) and `ParkChanges::SCHEMA_VERSION` as they stand at this migration
SELECT 'park', park_id, '00000000-0000-7000-8000-000000000001', 1,
    jsonb_build_object('name_history', jsonb_build_object('added', jsonb_build_array(
        jsonb_build_object('position', position, 'name', name, 'first_used', null)
    ))),
    now()
FROM appended;

INSERT INTO change (record_type, record_id)
SELECT 'park', park_id FROM appended;
