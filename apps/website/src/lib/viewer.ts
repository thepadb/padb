// The signed-in person as the website shows them. See ADR 0013
import type { Role } from '@padb/api-client/internal';

/**
 * The signed-in person, or null when signed out. `username` is null until they onboard, and undefined when the
 * internal API couldn't say, so pages still load and nothing sends them to the welcome page on that account.
 * `termsOutdated` is whether they accepted contributor terms older than the current ones, so must accept those to edit.
 * `role` is undefined until they onboard, or when the internal API couldn't say.
 */
export type Viewer = {
    email: string;
    username: string | null | undefined;
    termsOutdated: boolean;
    role: Role | undefined;
} | null;

/** What `GET /contributors/me` answered, or that it couldn't be reached. */
export type MyContributorAnswer =
    | { status: number; username?: string; termsVersion?: string; role?: Role }
    | 'unreachable';

/** The viewer's username from `answer`. */
export function usernameFrom(answer: MyContributorAnswer): string | null | undefined {
    if (answer === 'unreachable') return undefined;
    if (answer.status === 404) return null;
    return answer.username;
}

/** Whether the Contributor in `answer` accepted contributor terms other than `current`. See ADR 0013 */
export function termsOutdatedFrom(answer: MyContributorAnswer, current: string): boolean {
    return answer !== 'unreachable' && answer.status === 200 && answer.termsVersion !== current;
}

/** Whether `viewer` must accept the current contributor terms before they edit. */
export function needsTerms(viewer: Viewer): boolean {
    return canEdit(viewer) && Boolean(viewer?.termsOutdated);
}

/** Whether `viewer` has onboarded, so may create and edit records. See ADR 0013 */
export function canEdit(viewer: Viewer): boolean {
    return Boolean(viewer?.username);
}

/** The roles from least to most trusted, as the API orders them. See ADR 0013 */
export const roles: ReadonlyArray<Role> = ['contributor', 'trusted_contributor', 'moderator', 'admin'];

/** Whether `viewer` is onboarded with `least` or a more trusted role. */
function atLeast(viewer: Viewer, least: Role): boolean {
    return canEdit(viewer) && viewer?.role !== undefined && roles.indexOf(viewer.role) >= roles.indexOf(least);
}

/** Whether `viewer` may read the review queue: Trusted Contributors and above. See ADR 0013 */
export function canReview(viewer: Viewer): boolean {
    return atLeast(viewer, 'trusted_contributor');
}

/** Whether `viewer` may Accept others' Pending Revisions: Moderators and Admins. See ADR 0013 */
export function canAccept(viewer: Viewer): boolean {
    return atLeast(viewer, 'moderator');
}

/** The letter on a signed-in person's avatar: their username's first, or their email's until they have one. */
export function accountInitial(viewer: NonNullable<Viewer>): string {
    return ([...(viewer.username || viewer.email)][0] ?? '').toUpperCase();
}
