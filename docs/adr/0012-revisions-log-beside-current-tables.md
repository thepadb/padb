# Current tables hold accepted data; Revisions are a typed log beside them

Each record type has ordinary tables holding only its current, accepted state (`parks`, `areas`, `park_names`...), so reads, filters and constraints are plain SQL. Every save also writes one row to a single `revisions` table in the same transaction: one save of one record, including its Areas, with creation as the first Revision. We rejected event sourcing (Revisions as the only truth, tables rebuilt by replay) because every read model, migration and fix would have to replay history, and we rejected snapshot tables per record type because every schema change would be made twice.

`revisions.changes` is JSONB holding only the fields that changed, each as `{ "from": ..., "to": ... }`; list fields hold `added`, `removed` and `changed` by ID. Each record type writes its own serde struct and decodes the model's JSON object according to its `schema_version`, so old Revisions still decode after fields are renamed (ADR 0024). The public view exposes only metadata, including the proposed `name` of an Accepted Revision when that field was applied.

## Saving lists

For an existing Park, its save function locks the Park row in the same transaction, checks the version submitted by the form, and refuses a stale version before writing a Revision. A successful save writes the Revision, updates the Park and increments its version before committing.

Lists without their own IDs (Status History, Name History) are saved whole: the record's rows are deleted and the new list inserted, numbered by position, in one transaction. Areas have public IDs that Rides and consumers rely on, so they are updated by ID, with new ones inserted and removed ones deleted; an Area that still has Rides cannot be removed.

## Review states

System saves and saves from Contributors past review are accepted immediately and set `accepted_at`. The public Revisions resource lists metadata for Revisions of Parks that have been public, not their change payloads.

State is derived from who accepted and rejected a Revision, never written: `revisions.state` is a generated column working it out, so every query reads it the same. CHECK constraints allow only these combinations:

| `accepted_at` | `rejected_at` | State |
|---|---|---|
| null | null | Pending |
| set | null | Accepted (`accepted_by` null means accepted automatically) |
| null | set | Rejected while Pending |
| set | set, not earlier | Accepted, later Rejected |

`rejected_by` and `rejected_at` are always set together, and `rejected_reason` is optional and public.

A Revision from a Contributor who has not passed review is Pending and changes nothing anyone else sees. Accepting applies it; any field a later Revision has already changed is skipped and listed in `superseded_fields`, but the Revision still counts as Accepted for its Contributor. A Moderator accepting a Pending Revision applies it even if a field has since been Locked.

Rejecting an Accepted Revision sets its fields back to their values before it, except fields a later Revision has since changed; other Revisions stand. No new Revision is written: the Revision is marked Rejected and the Change Feed records the record as changed (ADR 0011).

### Areas are judged one by one

Status History, Name History and Operator History are one field each, but each of a Park's Areas counts as a field of its own, since Areas have IDs and changes to different ones don't conflict. Accepting skips, and Rejecting keeps, only an Area that a later Revision added, renamed or removed (even if it was since changed back), or that the change no longer fits; the Revision's other Areas still apply. Areas are matched by ID, never by name, so two Revisions adding an Area of the same name both apply, as two saves would. Accepting or Rejecting a Revision that would remove an Area records are still tagged with is refused whole, as a save is.

`superseded_fields` and `kept_fields` name each skipped Area as `areas.<id>`, never `areas`, so the review queue can show which were skipped. We chose this over separate columns for Areas as it needs no migration, and every reader already treats the two as lists of names. Revisions Accepted or Rejected before this rule name the whole field as `areas`, which still means every Area in the Revision.

`superseded_fields` is public, in `/api/v1` and the Dumps, so both now carry `areas.<id>` names. ADR 0014 sends breaking changes to `/api/v2` but doesn't define one; we don't count this as one, as the field is still a list of field names and `areas` keeps its meaning. A consumer that looks only for `areas` must now look for `areas.<id>` too.

## Removed IDs

There is no tombstone table; the app works out what an ID means from what exists:

1. A current row: return it.
2. A Merge redirect: `301` to the survivor (ADR 0003).
3. Any Revision for the ID was ever Accepted: it was public once, so `410 Gone`, with the creation Revision's `rejected_at` as when it was removed.
4. Otherwise: `404`.

Rejecting an Accepted creation removes the record. An Admin Delete is the same Rejection plus erasing the content of every Revision of that record, so spam, legal takedowns and personal data leave only bare Revision rows.
