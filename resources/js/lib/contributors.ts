import type { Role } from '@/generated/types';
import { dayOf } from '@/lib/revisions';

const roleTitles: Record<Role, string | null> = {
    contributor: null,
    trusted_contributor: 'Trusted Contributor',
    moderator: 'Moderator',
    admin: 'Admin',
};

export function roleTitle(role: Role): string | null {
    return roleTitles[role];
}

export function joinedOn(createdAt: string): string {
    return `Joined ${dayOf(createdAt)}`;
}
