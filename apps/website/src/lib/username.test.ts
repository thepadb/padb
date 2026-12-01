import { describe, expect, it } from 'vitest';
import { usernameProblem } from './username';

describe('usernameProblem', () => {
    it('takes 3 to 30 of A-Z, a-z, 0-9, _ and -', () => {
        for (const username of ['abc', 'JustCarty', 'coaster_fan-99', 'deleted', 'z'.repeat(30)]) {
            expect(usernameProblem(username), username).toBeUndefined();
        }
    });

    it('says when it is too short or too long', () => {
        expect(usernameProblem('ab')).toBe('Use 3 to 30 characters.');
        expect(usernameProblem('z'.repeat(31))).toBe('Use 3 to 30 characters.');
    });

    it('says when it has other characters', () => {
        for (const username of ['ali ce', 'alicé', 'ali.ce']) {
            expect(usernameProblem(username), username).toBe('Use only letters, numbers, _ and -.');
        }
    });

    it('refuses reserved names', () => {
        for (const username of ['system', 'admin', 'moderator', 'padb', 'PADB', 'deleted-alice', 'Deleted-Alice']) {
            expect(usernameProblem(username), username).toBe('That username is reserved. Choose another.');
        }
    });
});
