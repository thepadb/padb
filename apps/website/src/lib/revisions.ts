// How Revisions are worded: their states, the notice on a sheet with Pending ones, fields Superseded on Accepting and
// kept on Rejecting, the records they save, and when they were saved, Accepted and Rejected. See GLOSSARY.md and
// ADR 0012
import type { RevisionState } from '@padb/api-client/internal';

/** The ID of "Your Revisions" in settings, where a Pending creation takes its author. */
export const yourRevisionsId = 'your-revisions';

/** A Revision's state as people see it: a Rejected one its author Withdrew is told apart. */
export type ShownState = RevisionState | 'withdrawn';

/** How people see the state of `revision`: "withdrawn" for a Rejection by its own author while Pending. */
export function shownState(revision: { state: RevisionState; withdrawn: boolean }): ShownState {
    return revision.state === 'rejected' && revision.withdrawn ? 'withdrawn' : revision.state;
}

const stateNames: Record<ShownState, string> = {
    pending: 'Awaiting review',
    accepted: 'Accepted',
    rejected: 'Rejected',
    withdrawn: 'Withdrawn',
};

/** A Revision's state as people read it, from `shownState` or the API's state. */
export function revisionStateName(state: ShownState): string {
    return stateNames[state];
}

/** What a sheet says when the signed-in Contributor has `count` Pending Revisions for it; nothing when none. */
export function pendingNotice(count: number): string {
    if (count === 0) return '';
    if (count === 1) return 'Your edit to this Park is awaiting review. Until it’s accepted, only you know about it.';
    return `Your ${count} edits to this Park are awaiting review. Until they’re accepted, only you know about them.`;
}

/** A Park's fields as its sheet names them, by the names Revisions give them. */
const fieldNames: Record<string, string> = {
    name: 'Name',
    country: 'Country',
    status_history: 'Status History',
    name_history: 'Name History',
    areas: 'Areas',
};

/** `fields` as the sheet names them, listed as a sentence would. */
function listed(fields: ReadonlyArray<string>): string {
    const names = fields.map(field => fieldNames[field] ?? field);
    return names.length === 1 ? names[0] : `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`;
}

/** Which of an Accepted Revision's fields were Superseded, so not applied; nothing when none were. */
export function supersededNote(fields: ReadonlyArray<string>): string {
    if (fields.length === 0) return '';
    return `Not applied, as ${fields.length === 1 ? 'it' : 'they'} changed since: ${listed(fields)}.`;
}

/** Which of a Rejected Revision's fields were left as they are, as they changed since; nothing when none were. */
export function keptNote(fields: ReadonlyArray<string>): string {
    if (fields.length === 0) return '';
    const one = fields.length === 1;
    return `Left as ${one ? 'it is' : 'they are'}, as ${one ? 'it' : 'they'} changed since: ${listed(fields)}.`;
}

/** The day of `timestamp` in UTC, the same wherever it's rendered. */
export function dayOf(timestamp: string): string {
    return new Date(timestamp).toLocaleDateString('en-GB', {
        day: 'numeric',
        month: 'long',
        year: 'numeric',
        timeZone: 'UTC',
    });
}

/** When a Revision was saved, from its `created_at`. */
export function savedOn(createdAt: string): string {
    return `Saved ${dayOf(createdAt)}`;
}

/** The day of `timestamp`, to follow what was done or who did it, e.g. "on 4 December 2026". */
export function onDay(timestamp: string): string {
    return `on ${dayOf(timestamp)}`;
}

/** When a Revision was Accepted, from its `accepted_at`. */
export function acceptedOn(acceptedAt: string): string {
    return `Accepted ${dayOf(acceptedAt)}`;
}

/**
 * The record a Revision saves, as a list of Revisions names it: by its name now, or as removed when it has none, or as
 * deleted once an Admin Delete erased its content. See GLOSSARY.md
 */
export function revisionRecordName(revision: { record: { name: string | null }; erased_at: string | null }): string {
    if (revision.erased_at) return 'A deleted Park';
    return revision.record.name ?? 'A removed Park';
}
