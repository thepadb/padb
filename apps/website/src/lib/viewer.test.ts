import { describe, expect, it } from 'vitest';
import type { Role } from '@padb/api-client/internal';
import {
    accountInitial,
    canAccept,
    canEdit,
    canReview,
    needsTerms,
    termsOutdatedFrom,
    usernameFrom,
    type Viewer,
} from './viewer';

/** A signed-in viewer, on the current terms unless told otherwise. */
function viewer(username: string | null | undefined, termsOutdated = false, role?: Role): NonNullable<Viewer> {
    return { email: 'a@example.com', username, termsOutdated, role };
}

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

describe('termsOutdatedFrom', () => {
    it('is true only for a Contributor who accepted another version than `current`', () => {
        expect(termsOutdatedFrom({ status: 200, username: 'alice', termsVersion: '2026-12-01' }, '2027-01-01')).toBe(
            true,
        );
        expect(termsOutdatedFrom({ status: 200, username: 'alice', termsVersion: '2027-01-01' }, '2027-01-01')).toBe(
            false,
        );
    });

    it("is false before onboarding, or when the internal API can't say, so no page asks for terms on that", () => {
        expect(termsOutdatedFrom({ status: 404 }, '2027-01-01')).toBe(false);
        expect(termsOutdatedFrom({ status: 503 }, '2027-01-01')).toBe(false);
        expect(termsOutdatedFrom('unreachable', '2027-01-01')).toBe(false);
    });
});

describe('canEdit', () => {
    it('lets only someone onboarded edit', () => {
        expect(canEdit(viewer('alice'))).toBe(true);
        expect(canEdit(viewer(null))).toBe(false);
        expect(canEdit(viewer(undefined))).toBe(false);
        expect(canEdit(null)).toBe(false);
    });
});

describe('needsTerms', () => {
    it('asks only an onboarded Contributor on old terms to accept the current ones', () => {
        expect(needsTerms(viewer('alice', true))).toBe(true);
        expect(needsTerms(viewer('alice'))).toBe(false);
        expect(needsTerms(viewer(null))).toBe(false);
        expect(needsTerms(null)).toBe(false);
    });
});

describe('accountInitial', () => {
    it("is the username's first letter, capitalised", () => {
        expect(accountInitial(viewer('justcarty'))).toBe('J');
    });

    it('falls back to the email before onboarding, or when the API cannot say', () => {
        expect(accountInitial({ ...viewer(null), email: 'bea@example.com' })).toBe('B');
        expect(accountInitial({ ...viewer(undefined), email: 'bea@example.com' })).toBe('B');
    });

    it('keeps a character outside the BMP whole', () => {
        expect(accountInitial({ ...viewer(null), email: '😀@example.com' })).toBe('😀');
    });
});

describe('canReview and canAccept', () => {
    it('let Trusted Contributors and above review, and only Moderators and Admins Accept', () => {
        const can = (role?: Role) => [canReview(viewer('alice', false, role)), canAccept(viewer('alice', false, role))];
        expect(can('contributor')).toEqual([false, false]);
        expect(can('trusted_contributor')).toEqual([true, false]);
        expect(can('moderator')).toEqual([true, true]);
        expect(can('admin')).toEqual([true, true]);
    });

    it("are false signed out, before onboarding, or when the internal API can't say", () => {
        expect([canReview(null), canAccept(null)]).toEqual([false, false]);
        expect(canReview(viewer(null))).toBe(false);
        expect(canAccept(viewer(undefined))).toBe(false);
    });
});
