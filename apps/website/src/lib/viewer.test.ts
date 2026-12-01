import { describe, expect, it } from 'vitest';
import { usernameFrom } from './viewer';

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
