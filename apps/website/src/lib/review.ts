// How the review page words a Revision: who made it, and each field it changes beside the record as it is now, lists
// entry by entry. See ADR 0012 and ADR 0013
import type { Area, NameHistoryEntry, Park, StatusHistoryEntry } from '@padb/api-client';
import type { RevisionForReview } from '@padb/api-client/internal';
import { countryName } from './country';
import { partialDateName } from './partial-date';
import { statusName } from './status';

/** A Revision for review as the page uses it: its record's current values without `resort`, always null until Resorts exist. */
export type RevisionToReview = Omit<RevisionForReview, 'current'> & { current: Omit<Park, 'resort'> | null };

/** How a Revision's Contributor's Revisions have fared, so a reviewer can judge how careful to be. */
export function contributorStanding({ accepted, rejected }: RevisionForReview['contributor']): string {
    return `${accepted} Accepted, ${rejected} Rejected`;
}

/** One entry of a list a Revision changes: what it was (null when added) and what it proposes (null when removed). */
export type ReviewEntry = {
    change: 'Added' | 'Removed' | 'Changed';
    /** Where in a history it is, e.g. "Entry 2"; null for Areas, which aren't in an order of their own */
    at: string | null;
    before: string | null;
    proposed: string | null;
};

/**
 * A field a Revision changes, worded. A value: before the save (null on creation), proposed and current (null with no
 * record yet). A list: entry by entry, then the list as it is now (null with no record yet). Either way, whether it has
 * changed since, as the API works it out: for a Pending Revision, so Accepting would skip it; for an Accepted one, so
 * Rejecting would leave it as it is, as it would one never applied; for a Rejected one, so Rejecting left it, or it was
 * never applied. See ADR 0012
 */
export type ReviewField = { field: string; changedSince: boolean } & (
    | { kind: 'value'; before: string | null; proposed: string | null; current: string | null }
    | { kind: 'list'; entries: Array<ReviewEntry>; current: Array<string> | null }
);

/** Whether Accepting would apply none of `fields`, or Rejecting set none back, every one having changed since. */
export function appliesNothing(fields: Array<ReviewField>): boolean {
    return fields.length > 0 && fields.every(field => field.changedSince);
}

function statusEntry({ status, began }: StatusHistoryEntry): string {
    return `${statusName(status)}, ${began ? partialDateName(began) : 'date unknown'}`;
}

function nameEntry({ name, first_used }: NameHistoryEntry): string {
    return first_used ? `${name}, first used ${partialDateName(first_used)}` : name;
}

/** A history's change entry by entry: removed ones at their positions before, then changed and added at theirs after. */
function historyEntries<E>(
    change: {
        added?: Array<E & { position: number }>;
        removed?: Array<E & { position: number }>;
        changed?: Array<{ position: number; from: E; to: E }>;
    },
    word: (entry: E) => string,
): Array<ReviewEntry> {
    const at = (position: number) => `Entry ${position + 1}`;
    return [
        ...(change.removed ?? []).map(entry => ({
            change: 'Removed' as const,
            at: at(entry.position),
            before: word(entry),
            proposed: null,
        })),
        ...(change.changed ?? []).map(entry => ({
            change: 'Changed' as const,
            at: at(entry.position),
            before: word(entry.from),
            proposed: word(entry.to),
        })),
        ...(change.added ?? []).map(entry => ({
            change: 'Added' as const,
            at: at(entry.position),
            before: null,
            proposed: word(entry),
        })),
    ];
}

/** Each field `revision` changes, in the order a Park's sheet shows them. */
export function reviewFields({
    state,
    changes,
    current,
    superseded_fields,
    kept_fields,
}: RevisionToReview): Array<ReviewField> {
    const fields: Array<ReviewField> = [];
    // Once Accepted, and once Rejected after, those Rejecting would leave, or left
    const left = state === 'pending' ? superseded_fields : [...superseded_fields, ...kept_fields];
    const changedSince = (key: keyof RevisionToReview['changes']) => left.includes(key);
    const value = (
        field: string,
        key: 'name' | 'country',
        change: { from: string | null; to: string | null },
        now: string | null,
    ) => {
        fields.push({
            kind: 'value',
            field,
            before: change.from,
            proposed: change.to,
            current: now,
            changedSince: changedSince(key),
        });
    };
    const word = (code: string | null) => (code === null ? null : countryName(code));
    if (changes.name) value('Name', 'name', changes.name, current?.name ?? null);
    if (changes.country) {
        value(
            'Country',
            'country',
            { from: word(changes.country.from), to: word(changes.country.to) },
            word(current?.country ?? null),
        );
    }
    if (changes.status_history) {
        fields.push({
            kind: 'list',
            field: 'Status History',
            entries: historyEntries(changes.status_history, statusEntry),
            current: current?.status_history.map(statusEntry) ?? null,
            changedSince: changedSince('status_history'),
        });
    }
    if (changes.name_history) {
        fields.push({
            kind: 'list',
            field: 'Name History',
            entries: historyEntries(changes.name_history, nameEntry),
            current: current?.name_history.map(nameEntry) ?? null,
            changedSince: changedSince('name_history'),
        });
    }
    if (changes.areas) {
        const { added = [], removed = [], changed = [] } = changes.areas;
        fields.push({
            kind: 'list',
            field: 'Areas',
            entries: [
                ...removed.map(area => ({ change: 'Removed' as const, at: null, before: area.name, proposed: null })),
                ...changed.map(area => ({
                    change: 'Changed' as const,
                    at: null,
                    before: area.name?.from ?? null,
                    proposed: area.name?.to ?? null,
                })),
                ...added.map(area => ({ change: 'Added' as const, at: null, before: null, proposed: area.name })),
            ],
            current: current?.areas.map((area: Area) => area.name) ?? null,
            changedSince: changedSince('areas'),
        });
    }
    return fields;
}
