// Rejecting a Pending Revision through the internal API as the signed-in Contributor: from the review queue, or as its
// author Withdrawing it, from there or "Your Revisions". See ADR 0012 and ADR 0013
import { createServerFn } from '@tanstack/react-start';
import { getRequestHeaders } from '@tanstack/react-start/server';
import { internalApiAs, reached } from '@/lib/internal-api.server';

/** The most characters a reason may have, as the API allows. */
export const maxReasonLength = 500;

/** That Rejecting worked, or why it failed, in words for whoever pressed it. */
export type RejectResult = { rejected: true } | { failure: string };

/**
 * Rejects the Pending Revision `id` as the signed-in Contributor: a Trusted Contributor or above reviewing it, or its own
 * Contributor Withdrawing it. A `reason` is public; the API gives none for a blank one.
 */
export const rejectRevision = createServerFn({ method: 'POST' })
    .validator((data: { id: string; reason?: string }) => data)
    .handler(async ({ data: { id, reason } }): Promise<RejectResult> => {
        const caller = await internalApiAs(getRequestHeaders());
        if (!caller) return { failure: 'Sign in again, then try again.' };
        const answer = await reached(
            'reject a Revision',
            caller.api.POST('/revisions/{id}/reject', {
                params: { path: { id } },
                body: { reason },
            }),
        );
        if (answer?.data) return { rejected: true };
        // Refused for the caller's role, reviewed since, or a reason too long, each saying so
        if (answer?.error && [403, 404, 409, 422].includes(answer.response.status))
            return { failure: answer.error.error };
        return { failure: 'Something went wrong. Try again.' };
    });
