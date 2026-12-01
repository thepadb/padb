import { describe, expect, it } from 'vitest';
import { canEdit, usernameFrom } from './viewer';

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
