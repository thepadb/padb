import { describe, expect, it } from 'vitest';
import { emailLimit } from './email-limit';

describe('emailLimit', () => {
    const hour = 60 * 60 * 1000;

    function limitAt(max: number) {
        let now = 0;
        const allow = emailLimit({ max, windowMs: hour, now: () => now });
        return { allow, wait: (ms: number) => (now += ms) };
    }

    it('allows up to `max` emails to an address within the window', () => {
        const { allow } = limitAt(2);
        expect([allow('a@example.com'), allow('a@example.com'), allow('a@example.com')]).toEqual([true, true, false]);
    });

    it('counts each address on its own', () => {
        const { allow } = limitAt(1);
        expect([allow('a@example.com'), allow('b@example.com')]).toEqual([true, true]);
    });

    it('counts an address the same in any case', () => {
        const { allow } = limitAt(1);
        allow('a@example.com');
        expect(allow('A@Example.com')).toBe(false);
    });

    it('allows again once the earliest email leaves the window', () => {
        const { allow, wait } = limitAt(1);
        allow('a@example.com');
        wait(hour - 1);
        expect(allow('a@example.com')).toBe(false);
        wait(1);
        expect(allow('a@example.com')).toBe(true);
    });

    it("doesn't count a refused email", () => {
        const { allow, wait } = limitAt(1);
        allow('a@example.com');
        wait(hour / 2);
        allow('a@example.com');
        wait(hour / 2);
        expect(allow('a@example.com')).toBe(true);
    });
});
