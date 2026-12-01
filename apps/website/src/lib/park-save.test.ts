import type { NameHistoryEntry } from '@padb/api-client';
import { describe, expect, it } from 'vitest';
import { nameHistoryAfter, saveErrors } from './park-save';

describe('saveErrors', () => {
    it('puts a blank name beside the name, saying how to fix it', () => {
        expect(saveErrors(422, { error: 'name_history[0].name: A Park needs a name' })).toEqual({
            name: 'Enter the Park’s name.',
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
        });
        expect(
            saveErrors(422, {
                error: 'status_history[0].began: "1994-13" is not a Partial Date: use YYYY, YYYY-MM or YYYY-MM-DD',
            }),
        ).toEqual({ began: '"1994-13" is not a Partial Date: use YYYY, YYYY-MM or YYYY-MM-DD' });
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

describe('nameHistoryAfter', () => {
    const history: Array<NameHistoryEntry> = [
        { name: 'Alton Park', first_used: '1924' },
        { name: 'Alton Towers', first_used: null },
    ];

    it('adds a new name after the others when the Park was renamed', () => {
        expect(nameHistoryAfter(history, 'renamed', { name: 'Alton Towers Resort', first_used: '1996' })).toEqual([
            ...history,
            { name: 'Alton Towers Resort', first_used: '1996' },
        ]);
    });

    it('corrects the last entry when fixing a mistake', () => {
        expect(nameHistoryAfter(history, 'fix', { name: 'Alton Towers', first_used: '1980' })).toEqual([
            history[0],
            { name: 'Alton Towers', first_used: '1980' },
        ]);
    });

    it('leaves the history it was given alone', () => {
        const before = structuredClone(history);
        nameHistoryAfter(history, 'fix', { name: 'X', first_used: null });
        nameHistoryAfter(history, 'renamed', { name: 'Y', first_used: null });
        expect(history).toEqual(before);
    });
});
