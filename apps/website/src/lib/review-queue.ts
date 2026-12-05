// The review page's lists, Pending and recent Accepted and Rejected Revisions, Accepting, and promoting and returning
// Contributors to review, through the internal API as the signed-in reviewer. See ADR 0012 and ADR 0013
import { createServerFn } from '@tanstack/react-start';
import { getRequestHeaders } from '@tanstack/react-start/server';
import { internalApiAs, reached } from '@/lib/internal-api.server';
import type { RevisionToReview } from '@/lib/review';
import type { Page } from '@/lib/use-pages';

/** A page of the Revisions in `state` for review, after the cursor given; null if it can't be had. */
async function revisionsToReview(
    state: 'pending' | 'accepted' | 'rejected',
    after: string | undefined,
): Promise<Page<RevisionToReview> | null> {
    const caller = await internalApiAs(getRequestHeaders());
    if (!caller) return null;
    const answer = await reached(
        `list ${state} Revisions`,
        caller.api.GET('/revisions', { params: { query: { state, after } } }),
    );
    if (!answer?.data) return null;
    return { items: answer.data.revisions, next: answer.data.next };
}

/** A page of Pending Revisions, oldest first, after the cursor given; null if it can't be had. */
export const getPendingRevisions = createServerFn({ method: 'GET' })
    .validator((after: string | undefined) => after)
    .handler(({ data: after }) => revisionsToReview('pending', after));

/** A page of Accepted Revisions, most recently Accepted first, after the cursor given; null if it can't be had. */
export const getAcceptedRevisions = createServerFn({ method: 'GET' })
    .validator((after: string | undefined) => after)
    .handler(({ data: after }) => revisionsToReview('accepted', after));

/**
 * A page of Rejected Revisions, less Withdrawals and those Rejected with a Removal, most recently Rejected first, after
 * the cursor given; null if it can't be had.
 */
export const getRejectedRevisions = createServerFn({ method: 'GET' })
    .validator((after: string | undefined) => after)
    .handler(({ data: after }) => revisionsToReview('rejected', after));

/** What Accepting did: the fields Superseded, so not applied, or why it failed, in words for the reviewer. */
export type AcceptResult = { superseded: Array<string> } | { failure: string };

/** Accepts the Pending Revision `id` as the signed-in Moderator or Admin. */
export const acceptRevision = createServerFn({ method: 'POST' })
    .validator((id: string) => id)
    .handler(async ({ data: id }): Promise<AcceptResult> => {
        const caller = await internalApiAs(getRequestHeaders());
        if (!caller) return { failure: 'Sign in again, then accept it.' };
        const answer = await reached(
            'accept a Revision',
            caller.api.POST('/revisions/{id}/accept', { params: { path: { id } } }),
        );
        if (answer?.data) return { superseded: answer.data.superseded_fields };
        // Refused for the reviewer's role or their own Revision, or reviewed or removed since, each saying so
        if (answer?.error && [403, 404, 409].includes(answer.response.status)) return { failure: answer.error.error };
        return { failure: 'Something went wrong. Try again.' };
    });

/** That promoting worked, or why it failed, in words for the reviewer. */
export type PromoteResult = { promoted: true } | { failure: string };

/** Passes the Contributor `username` through review as the signed-in Moderator or Admin. See ADR 0013 */
export const promoteContributor = createServerFn({ method: 'POST' })
    .validator((username: string) => username)
    .handler(async ({ data: username }): Promise<PromoteResult> => {
        const caller = await internalApiAs(getRequestHeaders());
        if (!caller) return { failure: 'Sign in again, then promote them.' };
        const answer = await reached(
            'promote a Contributor',
            caller.api.POST('/contributors/{username}/promote', { params: { path: { username } } }),
        );
        if (answer?.response.status === 204) return { promoted: true };
        // Refused for the reviewer's role, or the Contributor's account deleted since, each saying so
        if (answer?.error && [403, 404].includes(answer.response.status)) return { failure: answer.error.error };
        return { failure: 'Something went wrong. Try again.' };
    });

/** That Demoting a Contributor worked, or why it failed, in words for the reviewer. */
export type DemoteResult = { demoted: true } | { failure: string };

/** Demotes the Contributor `username` as the signed-in Moderator or Admin. See ADR 0013 */
export const demoteContributor = createServerFn({ method: 'POST' })
    .validator((username: string) => username)
    .handler(async ({ data: username }): Promise<DemoteResult> => {
        const caller = await internalApiAs(getRequestHeaders());
        if (!caller) return { failure: 'Sign in again, then Demote them.' };
        const answer = await reached(
            'Demote a Contributor',
            caller.api.POST('/contributors/{username}/demote', { params: { path: { username } } }),
        );
        if (answer?.response.status === 204) return { demoted: true };
        // Refused for the reviewer's role, or the Contributor's account deleted since, each saying so
        if (answer?.error && [403, 404].includes(answer.response.status)) return { failure: answer.error.error };
        return { failure: 'Something went wrong. Try again.' };
    });
