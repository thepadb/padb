import { describe, expect, it } from 'vitest';
import { accountInitial, canEdit, usernameFrom } from './viewer';

describe('usernameFrom', () => {
    it('is the username once they have onboarded', () => {
        expect(usernameFrom({ status: 200, username: 'alice' })).toBe('alice');
    });

    it('is null before they onboard', () => {
        expect(usernameFrom({ status: 404 })).toBeNull();
    });

    it("is undefined when the internal API can't say, so no page sends them to the welcome page for it", () => {
        expect(usernameFrom({ status: 503 })).toBeUndefined();
        expect(usernameFrom({ status: 401 })).toBeUndefined();
        expect(usernameFrom('unreachable')).toBeUndefined();
    });
});

describe('canEdit', () => {
    it('lets only someone onboarded edit', () => {
        expect(canEdit({ email: 'a@example.com', username: 'alice' })).toBe(true);
        expect(canEdit({ email: 'a@example.com', username: null })).toBe(false);
        expect(canEdit({ email: 'a@example.com', username: undefined })).toBe(false);
        expect(canEdit(null)).toBe(false);
    });
});

describe('accountInitial', () => {
    it("is the username's first letter, capitalised", () => {
        expect(accountInitial({ email: 'a@example.com', username: 'justcarty' })).toBe('J');
    });

    it('falls back to the email before onboarding, or when the API cannot say', () => {
        expect(accountInitial({ email: 'bea@example.com', username: null })).toBe('B');
        expect(accountInitial({ email: 'bea@example.com', username: undefined })).toBe('B');
    });

    it('keeps a character outside the BMP whole', () => {
        expect(accountInitial({ email: '😀@example.com', username: null })).toBe('😀');
    });
});
