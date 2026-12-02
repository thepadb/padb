import type { NameHistoryEntry } from '@padb/api-client';
import { describe, expect, it } from 'vitest';
import { historyAfter, saveErrors, statusHistoryOf, termsOutdated } from './park-save';

describe('saveErrors', () => {
    it('puts a blank name beside the name, saying how to fix it', () => {
        expect(saveErrors(422, { error: 'name_history[0].name: A Park needs a name' })).toEqual({
            name: 'Enter the Park’s name.',
            'name_history[0].name': 'Enter the Park’s name.',
        });
    });

    it('puts a missing or unknown country beside the Country', () => {
        expect(saveErrors(422, { error: 'country: "" is not an ISO 3166-1 alpha-2 country code' })).toEqual({
            country: 'Choose the Park’s country.',
        });
    });

    it('puts a Status History error beside the Status or its date', () => {
        expect(saveErrors(422, { error: 'status_history[0].status: unknown variant `open`' })).toEqual({
            status: 'unknown variant `open`',
            'status_history[0].status': 'unknown variant `open`',
        });
        expect(
            saveErrors(422, {
                error: 'status_history[0].began: "1994-13" is not a Partial Date: use YYYY, YYYY-MM or YYYY-MM-DD',
            }),
        ).toEqual({
            began: '"1994-13" is not a Partial Date: use YYYY, YYYY-MM or YYYY-MM-DD',
            'status_history[0].began': '"1994-13" is not a Partial Date: use YYYY, YYYY-MM or YYYY-MM-DD',
        });
    });

    it('puts a blank Area name beside that Area, and the Areas', () => {
        expect(saveErrors(422, { error: 'areas[2].name: An Area needs a name' })).toEqual({
            areas: 'Enter the Area’s name.',
            'areas[2].name': 'Enter the Area’s name.',
        });
    });

    it('puts a blank name in the Name History beside its entry', () => {
        expect(saveErrors(422, { error: 'name_history[1].name: A Park needs a name' })).toEqual({
            name: 'Enter the Park’s name.',
            'name_history[1].name': 'Enter the Park’s name.',
        });
    });

    it('gives other refusals of the whole Name History to the name', () => {
        expect(
            saveErrors(422, {
                error: 'name_history: A Park needs at least one name, the last being its current name',
            }),
        ).toEqual({ name: 'A Park needs at least one name, the last being its current name' });
    });

    it('gives anything not about one fact as a failure', () => {
        expect(saveErrors(422, { error: 'This save changes nothing' })).toEqual({
            failure: 'This save changes nothing',
        });
    });

    it('passes on why a Contributor may not save', () => {
        expect(saveErrors(403, { error: 'Your account is banned from editing.', code: 'banned' })).toEqual({
            failure: 'Your account is banned from editing.',
        });
    });

    it('marks a refusal for old contributor terms, so the terms can be asked for', () => {
        const errors = saveErrors(403, { error: 'The contributor terms have changed.', code: 'terms_outdated' });
        expect(errors).toEqual({ failure: 'The contributor terms have changed.', code: 'terms_outdated' });
        expect(termsOutdated(errors)).toBe(true);
        expect(termsOutdated(saveErrors(403, { error: 'Banned.', code: 'banned' }))).toBe(false);
    });

    it('asks to sign in again when the token is refused', () => {
        expect(saveErrors(401, { error: 'Sign in again: no valid token was sent' })).toEqual({
            failure: 'Sign in again, then save.',
        });
    });

    it('never shows a server error’s text', () => {
        expect(saveErrors(500, { error: 'Something went wrong' })).toEqual({
            failure: 'Something went wrong. Try again.',
        });
        expect(saveErrors(502, undefined)).toEqual({ failure: 'Something went wrong. Try again.' });
    });
});

describe('historyAfter', () => {
    const history: Array<NameHistoryEntry> = [
        { name: 'Alton Park', first_used: '1924' },
        { name: 'Alton Towers', first_used: null },
    ];

    it('adds a new entry after the others', () => {
        expect(historyAfter(history, 'add', { name: 'Alton Towers Resort', first_used: '1996' })).toEqual([
            ...history,
            { name: 'Alton Towers Resort', first_used: '1996' },
        ]);
    });

    it('corrects the last entry when fixing a mistake', () => {
        expect(historyAfter(history, 'fix', { name: 'Alton Towers', first_used: '1980' })).toEqual([
            history[0],
            { name: 'Alton Towers', first_used: '1980' },
        ]);
    });

    it('leaves the history it was given alone', () => {
        const before = structuredClone(history);
        historyAfter(history, 'fix', { name: 'X', first_used: null });
        historyAfter(history, 'add', { name: 'Y', first_used: null });
        expect(history).toEqual(before);
    });
});

describe('statusHistoryOf', () => {
    it('gives the history to save when every entry has a Status', () => {
        expect(
            statusHistoryOf([
                { status: 'operating', began: '1980' },
                { status: 'closed', began: null },
            ]),
        ).toEqual({
            history: [
                { status: 'operating', began: '1980' },
                { status: 'closed', began: null },
            ],
        });
    });

    it('asks for a Status beside each entry without one, and beside the Status', () => {
        expect(
            statusHistoryOf([
                { status: 'operating', began: null },
                { status: null, began: '1990' },
                { status: null, began: null },
            ]),
        ).toEqual({
            errors: {
                status: 'Choose a Status.',
                'status_history[1].status': 'Choose a Status.',
                'status_history[2].status': 'Choose a Status.',
            },
        });
    });
});
