// Banning and unbanning accounts from their profiles, and who banned one and when, promoting and Demoting them from
// their profiles and the review page, through the internal API as the signed-in Moderator or Admin, and changing their
// roles as the signed-in Admin; the public API never says who banned one or changed a role. See ADR 0013 and ADR 0014
import type { Moderation, Role } from '@padb/api-client/internal';
import { createServerFn } from '@tanstack/react-start';
import { getRequestHeaders } from '@tanstack/react-start/server';
import { internalApiAs, reached } from '@/lib/internal-api.server';

/**
 * The account `username`'s ban, last role change and whether they're in review, as the signed-in Moderator or Admin
 * sees them; null for anyone else, or if it can't be had.
 */
export const getModeration = createServerFn({ method: 'GET' })
    .validator((username: string) => username)
    .handler(async ({ data: username }): Promise<Moderation | null> => {
        const caller = await internalApiAs(getRequestHeaders());
        if (!caller) return null;
        const answer = await reached(
            'read an account’s ban',
            caller.api.GET('/contributors/{username}/moderation', { params: { path: { username } } }),
        );
        // Refused for the viewer's role, or no account to ban, as for the system Contributor: the profile shows no ban
        return answer?.data ?? null;
    });

/**
 * That banning, unbanning, promoting, Demoting or changing a role worked, or why it failed, in words for the Moderator
 * or Admin.
 */
export type ModerationResult = { done: true } | { failure: string };

/**
 * What a ban, unban, promotion, Demotion or role change `answer` means: done on `204`, or its refusal, or that something
 * went wrong.
 */
function resultOf(answer: { response: Response; error?: { error: string } } | undefined): ModerationResult {
    if (answer?.response.status === 204) return { done: true };
    // Refused for the caller's role or theirs, or the account deleted since, each saying so
    if (answer?.error && [403, 404].includes(answer.response.status)) return { failure: answer.error.error };
    return { failure: 'Something went wrong. Try again.' };
}

/** Bans or unbans `username`, as `action` says, as the signed-in Moderator or Admin. */
async function changeBan(action: 'ban' | 'unban', username: string): Promise<ModerationResult> {
    const caller = await internalApiAs(getRequestHeaders());
    if (!caller) return { failure: `Sign in again, then ${action} them.` };
    const answer = await reached(
        `${action} an account`,
        caller.api.POST(`/contributors/{username}/${action}`, { params: { path: { username } } }),
    );
    return resultOf(answer);
}

/** Bans the account `username` as the signed-in Moderator or Admin. See ADR 0013 */
export const banContributor = createServerFn({ method: 'POST' })
    .validator((username: string) => username)
    .handler(({ data: username }) => changeBan('ban', username));

/** Unbans the account `username` as the signed-in Moderator or Admin. See ADR 0013 */
export const unbanContributor = createServerFn({ method: 'POST' })
    .validator((username: string) => username)
    .handler(({ data: username }) => changeBan('unban', username));

/** Gives the account `username` the role `role` as the signed-in Admin. See ADR 0013 */
export const changeRole = createServerFn({ method: 'POST' })
    .validator((change: { username: string; role: Role }) => change)
    .handler(async ({ data: { username, role } }): Promise<ModerationResult> => {
        const caller = await internalApiAs(getRequestHeaders());
        if (!caller) return { failure: 'Sign in again, then change their role.' };
        const answer = await reached(
            'change an account’s role',
            caller.api.POST('/contributors/{username}/role', { params: { path: { username } }, body: { role } }),
        );
        return resultOf(answer);
    });

/** Promotes or Demotes `username`, as `action` says, as the signed-in Moderator or Admin. */
async function changeReview(action: 'promote' | 'demote', username: string): Promise<ModerationResult> {
    // A glossary term, so capitalised
    const verb = action === 'demote' ? 'Demote' : 'promote';
    const caller = await internalApiAs(getRequestHeaders());
    if (!caller) return { failure: `Sign in again, then ${verb} them.` };
    const answer = await reached(
        `${verb} a Contributor`,
        caller.api.POST(`/contributors/{username}/${action}`, { params: { path: { username } } }),
    );
    return resultOf(answer);
}

/** Passes the Contributor `username` through review as the signed-in Moderator or Admin. See ADR 0013 */
export const promoteContributor = createServerFn({ method: 'POST' })
    .validator((username: string) => username)
    .handler(({ data: username }) => changeReview('promote', username));

/** Demotes the Contributor `username` as the signed-in Moderator or Admin. See ADR 0013 */
export const demoteContributor = createServerFn({ method: 'POST' })
    .validator((username: string) => username)
    .handler(({ data: username }) => changeReview('demote', username));
