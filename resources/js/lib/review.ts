import type { NameHistoryEntryResource, ParkResource, RecordType, StatusHistoryEntryResource } from '@/generated/types';
import { countryName } from './country';
import { parkUrl } from './park';
import { partialDateName } from './partial-date';
import { statusName } from './status';

/** The longest reason a Rejection may give; the server refuses longer (`MAX_REASON_LENGTH` in `src/models/review.rs`). */
export const MAX_REASON_LENGTH = 500;

type Change<T> = { from: T | null; to: T | null };
type History<T> = {
    added?: Array<T & { position: number }>;
    removed?: Array<T & { position: number }>;
    changed?: Array<{ position: number; from: T; to: T }>;
};
type ParkPayload = {
    name?: Change<string>;
    country?: Change<string>;
    name_history?: History<NameHistoryEntryResource>;
    status_history?: History<StatusHistoryEntryResource>;
    areas?: {
        added?: Array<{ id: string; name: string }>;
        removed?: Array<{ id: string; name: string }>;
        changed?: Array<{ id: string; name: Change<string> }>;
    };
};

const parkFieldNames: Record<string, string> = {
    name: 'Name',
    country: 'Country',
    name_history: 'Name History',
    status_history: 'Status History',
    areas: 'Areas',
};

type Row = { key: string; label?: string; before: string | null; proposed: string | null };
type Field = { key: string; rows: Array<Row>; current: string | null };

function historyRows<T>(history: History<T>, format: (entry: T) => string): Array<Row> {
    return [
        ...(history.removed ?? []).map(entry => ({
            key: `removed-${entry.position}`,
            label: `Removed entry ${entry.position + 1}`,
            before: format(entry),
            proposed: null,
        })),
        ...(history.changed ?? []).map(entry => ({
            key: `changed-${entry.position}`,
            label: `Changed entry ${entry.position + 1}`,
            before: format(entry.from),
            proposed: format(entry.to),
        })),
        ...(history.added ?? []).map(entry => ({
            key: `added-${entry.position}`,
            label: `Added entry ${entry.position + 1}`,
            before: null,
            proposed: format(entry),
        })),
    ];
}

function nameEntry({ name, first_used }: NameHistoryEntryResource): string {
    return first_used ? `${name}, first used ${partialDateName(first_used)}` : name;
}

function statusEntry({ status, began }: StatusHistoryEntryResource): string {
    return `${statusName(status)}, ${began ? partialDateName(began) : 'date unknown'}`;
}

function parkFields(payload: unknown, park: ParkResource | null): Array<Field> {
    const changes = payload as ParkPayload;
    const fields: Array<Field> = [];
    const country = (code: string | null) => (code ? countryName(code) : null);
    if (changes.name)
        fields.push({
            key: 'name',
            rows: [{ key: 'name', before: changes.name.from, proposed: changes.name.to }],
            current: park?.name ?? null,
        });
    if (changes.country)
        fields.push({
            key: 'country',
            rows: [{ key: 'country', before: country(changes.country.from), proposed: country(changes.country.to) }],
            current: country(park?.country ?? null),
        });
    if (changes.status_history)
        fields.push({
            key: 'status_history',
            rows: historyRows(changes.status_history, statusEntry),
            current: park?.status_history.map(statusEntry).join('; ') ?? null,
        });
    if (changes.name_history)
        fields.push({
            key: 'name_history',
            rows: historyRows(changes.name_history, nameEntry),
            current: park?.name_history.map(nameEntry).join('; ') ?? null,
        });
    if (changes.areas) {
        const { added = [], removed = [], changed = [] } = changes.areas;
        fields.push({
            key: 'areas',
            rows: [
                ...removed.map(area => ({ key: area.id, label: 'Removed', before: area.name, proposed: null })),
                ...changed.map(area => ({
                    key: area.id,
                    label: 'Changed',
                    before: area.name.from,
                    proposed: area.name.to,
                })),
                ...added.map(area => ({ key: area.id, label: 'Added', before: null, proposed: area.name })),
            ],
            current: park?.areas.map(area => area.name).join('; ') ?? null,
        });
    }
    return fields;
}

type RecordReview = {
    label: string;
    fieldNames: Record<string, string>;
    fields: (payload: unknown, current: unknown) => Array<Field>;
    url: (current: unknown) => string | null;
    recordUrl: (record: { id: string; name: string | null }) => string;
};

// See ADR 0012.
export const recordReviews: Record<RecordType, RecordReview> = {
    park: {
        label: 'Park',
        fieldNames: parkFieldNames,
        fields: (payload, current) => parkFields(payload, current as ParkResource | null),
        url: current => (current ? parkUrl(current as ParkResource) : null),
        recordUrl: ({ id, name }) => parkUrl({ id, name: name ?? '' }),
    },
};

type Recent = { id: string; accepted_at: string | null };

/** Recent Revisions with those Rejected from this page put back, most recently Accepted first, as the server orders them. */
export function withRejected<T extends Recent>(revisions: Array<T>, rejected: Array<T>): Array<T> {
    const shown = new Set(revisions.map(revision => revision.id));
    const later = (a: T, b: T) => (b.accepted_at ?? '').localeCompare(a.accepted_at ?? '') || b.id.localeCompare(a.id);
    return [...revisions, ...rejected.filter(revision => !shown.has(revision.id))].sort(later);
}
