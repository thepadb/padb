import type { RevisionForReview } from '@padb/api-client/internal';
import { describe, expect, it } from 'vitest';
import { appliesNothing, contributorStanding, reviewFields } from './review';

/** A Pending update of Alton Towers, changing only `changes`, beside the Park as it is now; `superseded` would be skipped. */
function revision(
    changes: RevisionForReview['changes'],
    current: RevisionForReview['current'],
    superseded: Array<string> = [],
): RevisionForReview {
    return {
        id: '0193a000-0000-7000-8000-000000000001',
        record: { type: 'park', id: '0193a000-0000-7000-8000-000000000002', name: 'Alton Towers' },
        contributor: { username: 'newcomer', accepted: 0, rejected: 0, in_review: true, has_account: true },
        created_at: '2026-12-03T10:15:00Z',
        accepted_at: null,
        state: 'pending',
        changes,
        current,
        superseded_fields: superseded,
        kept_fields: [],
        rejected_at: null,
        rejected_reason: null,
        rejected_by: null,
        erased_at: null,
    };
}

const altonTowers: NonNullable<RevisionForReview['current']> = {
    id: '0193a000-0000-7000-8000-000000000002',
    name: 'Alton Towers',
    country: 'FR',
    resort: null,
    status_history: [{ status: 'operating', began: '1980' }],
    name_history: [{ name: 'Alton Towers', first_used: null }],
    areas: [
        { id: 'a1', name: 'Forbidden Valley' },
        { id: 'a2', name: 'Mutiny Bay' },
    ],
};

describe('contributorStanding', () => {
    it('counts Accepted and Rejected Revisions', () => {
        expect(
            contributorStanding({ username: 'a', accepted: 1, rejected: 0, in_review: true, has_account: true }),
        ).toBe('1 Accepted, 0 Rejected');
        expect(
            contributorStanding({ username: 'a', accepted: 12, rejected: 3, in_review: false, has_account: true }),
        ).toBe('12 Accepted, 3 Rejected');
    });
});

describe('reviewFields', () => {
    it("gives each changed value's before, proposed and current, in the sheet's order, by their names", () => {
        const fields = reviewFields(
            revision(
                { country: { from: 'GB', to: 'IE' }, name: { from: 'Alton Towers', to: 'Alton Towers Resort' } },
                altonTowers,
                ['country'],
            ),
        );
        expect(fields).toEqual([
            {
                kind: 'value',
                field: 'Name',
                before: 'Alton Towers',
                proposed: 'Alton Towers Resort',
                current: 'Alton Towers',
                changedSince: false,
            },
            {
                kind: 'value',
                field: 'Country',
                before: 'United Kingdom',
                proposed: 'Ireland',
                current: 'France',
                changedSince: true,
            },
        ]);
    });

    it('gives history changes entry by entry, with the history as it is now and whether Accepting would skip it', () => {
        const [field] = reviewFields(
            revision(
                {
                    status_history: {
                        added: [{ position: 2, status: 'closed', began: '2026-01' }],
                        removed: [{ position: 0, status: 'announced', began: null }],
                        changed: [
                            {
                                position: 0,
                                from: { status: 'operating', began: '1980' },
                                to: { status: 'operating', began: '1980-04-04' },
                            },
                        ],
                    },
                },
                altonTowers,
                ['status_history'],
            ),
        );
        expect(field).toEqual({
            kind: 'list',
            field: 'Status History',
            entries: [
                { change: 'Removed', at: 'Entry 1', before: 'Announced, date unknown', proposed: null },
                {
                    change: 'Changed',
                    at: 'Entry 1',
                    before: 'Operating, 1980',
                    proposed: 'Operating, 4 April 1980',
                },
                { change: 'Added', at: 'Entry 3', before: null, proposed: 'Closed, January 2026' },
            ],
            current: ['Operating, 1980'],
            changedSince: true,
        });
    });

    it('gives Areas by name, and Name History with when each name was first used', () => {
        const fields = reviewFields(
            revision(
                {
                    name_history: { added: [{ position: 1, name: 'Alton Towers Resort', first_used: '1996' }] },
                    areas: {
                        added: [{ id: 'a3', name: 'X-Sector' }],
                        removed: [{ id: 'a2', name: 'Mutiny Bay' }],
                        changed: [{ id: 'a1', name: { from: 'Forbidden Valley', to: 'Gloomy Wood' } }],
                    },
                },
                altonTowers,
            ),
        );
        expect(fields).toEqual([
            {
                kind: 'list',
                field: 'Name History',
                entries: [
                    { change: 'Added', at: 'Entry 2', before: null, proposed: 'Alton Towers Resort, first used 1996' },
                ],
                current: ['Alton Towers'],
                changedSince: false,
            },
            {
                kind: 'list',
                field: 'Areas',
                entries: [
                    { change: 'Removed', at: null, before: 'Mutiny Bay', proposed: null },
                    { change: 'Changed', at: null, before: 'Forbidden Valley', proposed: 'Gloomy Wood' },
                    { change: 'Added', at: null, before: null, proposed: 'X-Sector' },
                ],
                current: ['Forbidden Valley', 'Mutiny Bay'],
                changedSince: false,
            },
        ]);
    });

    it('has nothing current for a creation, whose record has no current values yet', () => {
        const fields = reviewFields(
            revision(
                {
                    name: { from: null, to: 'Thorpe Park' },
                    areas: { added: [{ id: 'a9', name: 'Lost City' }] },
                },
                null,
            ),
        );
        expect(fields).toEqual([
            {
                kind: 'value',
                field: 'Name',
                before: null,
                proposed: 'Thorpe Park',
                current: null,
                changedSince: false,
            },
            {
                kind: 'list',
                field: 'Areas',
                entries: [{ change: 'Added', at: null, before: null, proposed: 'Lost City' }],
                current: null,
                changedSince: false,
            },
        ]);
    });

    it('takes whether a field changed since from the API, which knows of a value changed and changed back', () => {
        const [name] = reviewFields(
            revision({ name: { from: 'Alton Towers', to: 'Alton Towers Resort' } }, altonTowers, ['name']),
        );
        expect(name).toMatchObject({ current: 'Alton Towers', changedSince: true });
    });
});

describe('reviewFields of an Accepted Revision', () => {
    it('takes whether Rejecting would leave a field from those kept, and those never applied as Superseded', () => {
        const accepted: RevisionForReview = {
            ...revision(
                {
                    country: { from: 'GB', to: 'IE' },
                    name: { from: 'Alton Towers', to: 'Alton Towers Resort' },
                    status_history: { removed: [{ position: 0, status: 'operating', began: '1980' }] },
                },
                altonTowers,
                ['name'],
            ),
            state: 'accepted',
            accepted_at: '2026-12-04T09:00:00Z',
            kept_fields: ['country'],
        };
        expect(reviewFields(accepted).map(field => [field.field, field.changedSince])).toEqual([
            ['Name', true],
            ['Country', true],
            ['Status History', false],
        ]);
    });
});

describe('reviewFields of a Rejected Revision', () => {
    it('takes whether a field was left from those kept when Rejected, and those never applied as Superseded', () => {
        const rejected: RevisionForReview = {
            ...revision(
                {
                    country: { from: 'GB', to: 'IE' },
                    name: { from: 'Alton Towers', to: 'Alton Towers Resort' },
                    status_history: { removed: [{ position: 0, status: 'operating', began: '1980' }] },
                },
                altonTowers,
                ['name'],
            ),
            state: 'rejected',
            accepted_at: '2026-12-04T09:00:00Z',
            rejected_at: '2026-12-04T10:00:00Z',
            rejected_by: 'trusted',
            kept_fields: ['country'],
        };
        expect(reviewFields(rejected).map(field => [field.field, field.changedSince])).toEqual([
            ['Name', true],
            ['Country', true],
            ['Status History', false],
        ]);
    });
});

describe('appliesNothing', () => {
    it('is true only when every field a Revision changes would be skipped', () => {
        const changes = {
            country: { from: 'GB', to: 'IE' },
            name: { from: 'Alton Towers', to: 'Alton Towers Resort' },
        };
        expect(appliesNothing(reviewFields(revision(changes, altonTowers, ['name', 'country'])))).toBe(true);
        expect(appliesNothing(reviewFields(revision(changes, altonTowers, ['country'])))).toBe(false);
        expect(appliesNothing(reviewFields(revision(changes, null)))).toBe(false);
    });
});
