import { describe, expect, it } from 'vitest';
import {
    acceptedOn,
    keptNote,
    pendingNotice,
    onDay,
    revisionRecordName,
    revisionStateName,
    savedOn,
    shownState,
    supersededNote,
} from './revisions';

describe('revisionStateName', () => {
    it.each([
        ['pending', 'Awaiting review'],
        ['accepted', 'Accepted'],
        ['rejected', 'Rejected'],
        ['withdrawn', 'Withdrawn'],
    ] as const)('names %s "%s"', (state, name) => {
        expect(revisionStateName(state)).toBe(name);
    });
});

describe('shownState', () => {
    it.each([
        ['pending', false, 'pending'],
        ['accepted', false, 'accepted'],
        ['rejected', false, 'rejected'],
        ['rejected', true, 'withdrawn'],
    ] as const)('shows %s (withdrawn: %s) as %s', (state, withdrawn, shown) => {
        expect(shownState({ state, withdrawn })).toBe(shown);
    });

    it('names a Rejection by its own author "Withdrawn"', () => {
        expect(revisionStateName(shownState({ state: 'rejected', withdrawn: true }))).toBe('Withdrawn');
    });
});

describe('pendingNotice', () => {
    it('says nothing with nothing Pending', () => {
        expect(pendingNotice(0)).toBe('');
    });

    it('counts the changes awaiting review, so a second save changes what it says', () => {
        expect(pendingNotice(1)).toBe(
            'Your edit to this Park is awaiting review. Until it’s accepted, only you know about it.',
        );
        expect(pendingNotice(2)).toBe(
            'Your 2 edits to this Park are awaiting review. Until they’re accepted, only you know about them.',
        );
    });
});

describe('supersededNote', () => {
    it('says nothing when every field was applied', () => {
        expect(supersededNote([])).toBe('');
    });

    it('names the fields not applied, as the sheet names them', () => {
        expect(supersededNote(['country'])).toBe('Not applied, as it changed since: Country.');
        expect(supersededNote(['name', 'status_history', 'areas'])).toBe(
            'Not applied, as they changed since: Name, Status History and Areas.',
        );
    });

    it('shows a field it doesn’t know as the API names it', () => {
        expect(supersededNote(['opened'])).toBe('Not applied, as it changed since: opened.');
    });
});

describe('keptNote', () => {
    it('says nothing when every field was set back', () => {
        expect(keptNote([])).toBe('');
    });

    it('names the fields left as they are, as the sheet names them', () => {
        expect(keptNote(['country'])).toBe('Left as it is, as it changed since: Country.');
        expect(keptNote(['name', 'name_history'])).toBe(
            'Left as they are, as they changed since: Name and Name History.',
        );
    });
});

describe('acceptedOn', () => {
    it('says the day it was Accepted, in UTC', () => {
        expect(acceptedOn('2026-12-04T23:30:00Z')).toBe('Accepted 4 December 2026');
    });
});

describe('savedOn', () => {
    it('says the day it was saved, in UTC, so the server and the browser agree', () => {
        expect(savedOn('2026-12-03T23:30:00Z')).toBe('Saved 3 December 2026');
    });
});

describe('onDay', () => {
    it('says the day, in UTC, to follow who did something', () => {
        expect(onDay('2026-12-04T23:30:00Z')).toBe('on 4 December 2026');
    });
});

describe('revisionRecordName', () => {
    const revision = (name: string | null, erased_at: string | null = null) => ({
        record: { type: 'park' as const, id: '0193a5d6-0000-7000-8000-000000000001', name },
        erased_at,
    });

    it('names its record as it is now', () => {
        expect(revisionRecordName(revision('Alton Towers'))).toBe('Alton Towers');
    });

    it('says the record was removed when it has no name', () => {
        expect(revisionRecordName(revision(null))).toBe('A removed Park');
    });

    it('says the record was deleted once its content is erased', () => {
        expect(revisionRecordName(revision(null, '2026-12-04T23:30:00Z'))).toBe('A deleted Park');
    });
});
