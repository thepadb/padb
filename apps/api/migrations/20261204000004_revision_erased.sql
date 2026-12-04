-- Who erased a Revision's content, and when, by an Admin Delete of its record. Additive (ADR 0017). See ADR 0003 and
-- ADR 0012
ALTER TABLE revision ADD COLUMN erased_by uuid REFERENCES contributor (id);
ALTER TABLE revision ADD COLUMN erased_at timestamptz;
ALTER TABLE revision ADD CONSTRAINT revision_erasure_complete CHECK ((erased_by IS NULL) = (erased_at IS NULL));
