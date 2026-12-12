import type { Role } from '@/generated/types';
import { dayOf } from '@/lib/revisions';

/** Every role, from least to most trusted. */
export const roles: Array<Role> = ['contributor', 'trusted_contributor', 'moderator', 'admin'];

const roleNames: Record<Role, string> = {
    contributor: 'Contributor',
    trusted_contributor: 'Trusted Contributor',
    moderator: 'Moderator',
    admin: 'Admin',
};

/** A role's name, as GLOSSARY.md has it. */
export function roleName(role: Role): string {
    return roleNames[role];
}

/** A role as a profile names it, or null for a Contributor's, which every account has, so it says nothing. */
export function roleTitle(role: Role): string | null {
    return role === 'contributor' ? null : roleName(role);
}

/** A role named in a sentence, with its article: "a Moderator", "an Admin". */
export function aRole(role: Role): string {
    const name = roleName(role);
    return `${/^[AEIOU]/.test(name) ? 'an' : 'a'} ${name}`;
}

/** Whether going from the role `from` to `to` takes something away, so asks first. */
export function lowers(from: Role, to: Role): boolean {
    return roles.indexOf(to) < roles.indexOf(from);
}

// What each lowering takes away, as GLOSSARY.md has each role
const losses: Partial<Record<Role, Partial<Record<Role, string>>>> = {
    admin: {
        moderator: 'change roles or ban Moderators and Admins',
        trusted_contributor: 'change roles, Accept Revisions, Remove or Merge records, or ban accounts',
        contributor: 'change roles, Accept or Reject Revisions, Lock fields, Remove or Merge records, or ban accounts',
    },
    moderator: {
        trusted_contributor: 'Accept Revisions, Remove or Merge records, or ban accounts',
        contributor: 'Accept or Reject Revisions, Lock fields, Remove or Merge records, or ban accounts',
    },
    trusted_contributor: { contributor: 'Lock fields or Reject Revisions' },
};

/** What an account can no longer do once its role is lowered from `from` to `to`, or null if that doesn't lower it. */
export function roleLosses(from: Role, to: Role): string | null {
    return losses[from]?.[to] ?? null;
}

export function joinedOn(createdAt: string): string {
    return `Joined ${dayOf(createdAt)}`;
}

/** When an account was banned, as Moderators and Admins see on its profile. See ADR 0013 */
export function bannedOn(bannedAt: string): string {
    return `Banned on ${dayOf(bannedAt)}`;
}

/** When an account's role last changed, as Moderators and Admins see on its profile. See ADR 0013 */
export function roleChangedOn(roleChangedAt: string): string {
    return `Role changed on ${dayOf(roleChangedAt)}`;
}
