// The signed-in person as the website shows them. See ADR 0013

/**
 * The signed-in person, or null when signed out. `username` is null until they onboard, and undefined when the
 * internal API couldn't say, so pages still load and nothing sends them to the welcome page on that account.
 */
export type Viewer = { email: string; username: string | null | undefined } | null;

/** What `GET /contributors/me` answered, or that it couldn't be reached. */
export type MyContributorAnswer = { status: number; username?: string } | 'unreachable';

/** The viewer's username from `answer`. */
export function usernameFrom(answer: MyContributorAnswer): string | null | undefined {
    if (answer === 'unreachable') return undefined;
    if (answer.status === 404) return null;
    return answer.username;
}

/** Whether `viewer` has onboarded, so may create and edit records. See ADR 0013 */
export function canEdit(viewer: Viewer): boolean {
    return Boolean(viewer?.username);
}

/** The letter on a signed-in person's avatar: their username's first, or their email's until they have one. */
export function accountInitial(viewer: NonNullable<Viewer>): string {
    return ([...(viewer.username || viewer.email)][0] ?? '').toUpperCase();
}
