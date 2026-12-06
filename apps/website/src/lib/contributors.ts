// How Contributors are worded on their profiles: their role, when they joined, and for Moderators and Admins, when
// they were banned. See GLOSSARY.md and ADR 0013
import type { Role } from '@padb/api-client';
import { dayOf } from '@/lib/revisions';

const roleTitles: Record<Role, string | null> = {
    // Everyone who edits is a Contributor, so it says nothing
    contributor: null,
    trusted_contributor: 'Trusted Contributor',
    moderator: 'Moderator',
    admin: 'Admin',
};

/** A role as a profile names it, or null for a Contributor's, which every account has. */
export function roleTitle(role: Role): string | null {
    return roleTitles[role];
}

/** When a Contributor joined, from their `created_at`. */
export function joinedOn(createdAt: string): string {
    return `Joined ${dayOf(createdAt)}`;
}

/** When an account was banned, from its `banned_at`, as Moderators and Admins see on its profile. */
export function bannedOn(bannedAt: string): string {
    return `Banned on ${dayOf(bannedAt)}`;
}
