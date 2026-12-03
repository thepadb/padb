import { describe, expect, it } from 'vitest';
import { signedInRecently } from './fresh-session';

const day = 24 * 60 * 60;
const now = new Date('2026-12-03T12:00:00Z');

describe('signedInRecently', () => {
    it('is true for a session made within the fresh age', () => {
        expect(signedInRecently(new Date('2026-12-03T11:59:00Z'), day, now)).toBe(true);
        expect(signedInRecently(new Date('2026-12-02T12:00:01Z'), day, now)).toBe(true);
    });

    it('is false for one made the fresh age ago or longer', () => {
        expect(signedInRecently(new Date('2026-12-02T12:00:00Z'), day, now)).toBe(false);
        expect(signedInRecently(new Date('2026-11-01T12:00:00Z'), day, now)).toBe(false);
    });

    it('is always true when the fresh age is 0, as Better Auth reads it', () => {
        expect(signedInRecently(new Date('2020-01-01T00:00:00Z'), 0, now)).toBe(true);
    });
});
