import { describe, expect, it } from 'vitest';
import { accountInitial } from './account-initial';

describe('accountInitial', () => {
    it('capitalises the first letter of the username', () => {
        expect(accountInitial({ username: 'parksfan', email: 'reader@example.com' })).toBe('P');
    });

    it('falls back to the email before Onboarding', () => {
        expect(accountInitial({ username: null, email: 'reader@example.com' })).toBe('R');
    });

    it('keeps a character outside the BMP whole', () => {
        expect(accountInitial({ username: null, email: '😀@example.com' })).toBe('😀');
    });
});
