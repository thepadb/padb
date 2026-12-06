import { describe, expect, it } from 'vitest';
import { aRole, bannedOn, joinedOn, lowers, roleChangedOn, roleLosses, roleName, roleTitle } from './contributors';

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

describe('roleName', () => {
    it.each([
        ['contributor', 'Contributor'],
        ['trusted_contributor', 'Trusted Contributor'],
        ['moderator', 'Moderator'],
        ['admin', 'Admin'],
    ] as const)('names %s "%s", even a Contributor, for the role select', (role, name) => {
        expect(roleName(role)).toBe(name);
    });
});

describe('aRole', () => {
    it.each([
        ['contributor', 'a Contributor'],
        ['trusted_contributor', 'a Trusted Contributor'],
        ['moderator', 'a Moderator'],
        ['admin', 'an Admin'],
    ] as const)('names %s "%s" in a sentence', (role, name) => {
        expect(aRole(role)).toBe(name);
    });
});

describe('lowers', () => {
    it.each([
        ['admin', 'moderator', true],
        ['moderator', 'contributor', true],
        ['trusted_contributor', 'contributor', true],
        ['contributor', 'trusted_contributor', false],
        ['moderator', 'admin', false],
        ['moderator', 'moderator', false],
    ] as const)('says going from %s to %s lowers the role: %s', (from, to, lower) => {
        expect(lowers(from, to)).toBe(lower);
    });
});

describe('roleChangedOn', () => {
    it('says the day their role was last changed, in UTC, so the server and the browser agree', () => {
        expect(roleChangedOn('2026-12-03T23:30:00Z')).toBe('Role changed on 3 December 2026');
    });
});

describe('roleLosses', () => {
    it.each([
        ['admin', 'moderator', 'change roles or ban Moderators and Admins'],
        ['admin', 'trusted_contributor', 'change roles, Accept Revisions, Remove or Merge records, or ban accounts'],
        [
            'admin',
            'contributor',
            'change roles, Accept or Reject Revisions, Lock fields, Remove or Merge records, or ban accounts',
        ],
        ['moderator', 'trusted_contributor', 'Accept Revisions, Remove or Merge records, or ban accounts'],
        [
            'moderator',
            'contributor',
            'Accept or Reject Revisions, Lock fields, Remove or Merge records, or ban accounts',
        ],
        ['trusted_contributor', 'contributor', 'Lock fields or Reject Revisions'],
    ] as const)('says lowering %s to %s takes away: %s', (from, to, lost) => {
        expect(roleLosses(from, to)).toBe(lost);
    });

    it.each([
        ['contributor', 'admin'],
        ['moderator', 'moderator'],
    ] as const)('says nothing is taken away going from %s to %s', (from, to) => {
        expect(roleLosses(from, to)).toBeNull();
    });
});
