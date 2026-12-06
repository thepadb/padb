import { describe, expect, it } from 'vitest';
import { bannedOn, joinedOn, roleTitle } from './contributors';

describe('roleTitle', () => {
    it.each([
        ['trusted_contributor', 'Trusted Contributor'],
        ['moderator', 'Moderator'],
        ['admin', 'Admin'],
    ] as const)('names %s "%s"', (role, title) => {
        expect(roleTitle(role)).toBe(title);
    });

    it('names no role for a Contributor, as everyone is one', () => {
        expect(roleTitle('contributor')).toBeNull();
    });
});

describe('joinedOn', () => {
    it('says the day they joined, in UTC, so the server and the browser agree', () => {
        expect(joinedOn('2026-12-03T23:30:00Z')).toBe('Joined 3 December 2026');
    });
});

describe('bannedOn', () => {
    it('says the day they were banned, in UTC, so the server and the browser agree', () => {
        expect(bannedOn('2026-12-03T23:30:00Z')).toBe('Banned on 3 December 2026');
    });
});
