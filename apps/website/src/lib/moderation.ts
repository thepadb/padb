// Banning and unbanning accounts from their profiles, and who banned one and when, through the internal API as the
// signed-in Moderator or Admin; the public API never says. See ADR 0013 and ADR 0014
import type { Moderation } from '@padb/api-client/internal';
import { createServerFn } from '@tanstack/react-start';
import { getRequestHeaders } from '@tanstack/react-start/server';
import { internalApiAs, reached } from '@/lib/internal-api.server';

/** The account `username`'s ban, as the signed-in Moderator or Admin sees it; null for anyone else, or if it can't be had. */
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

/** That banning or unbanning worked, or why it failed, in words for the Moderator. */
export type BanResult = { done: true } | { failure: string };

/** Bans or unbans `username`, as `action` says, as the signed-in Moderator or Admin. */
async function changeBan(action: 'ban' | 'unban', username: string): Promise<BanResult> {
    const caller = await internalApiAs(getRequestHeaders());
    if (!caller) return { failure: `Sign in again, then ${action} them.` };
    const answer = await reached(
        `${action} an account`,
        caller.api.POST(`/contributors/{username}/${action}`, { params: { path: { username } } }),
    );
    if (answer?.response.status === 204) return { done: true };
    // Refused for the Moderator's role or theirs, or the account deleted since, each saying so
    if (answer?.error && [403, 404].includes(answer.response.status)) return { failure: answer.error.error };
    return { failure: 'Something went wrong. Try again.' };
}

/** Bans the account `username` as the signed-in Moderator or Admin. See ADR 0013 */
export const banContributor = createServerFn({ method: 'POST' })
    .validator((username: string) => username)
    .handler(({ data: username }) => changeBan('ban', username));

/** Unbans the account `username` as the signed-in Moderator or Admin. See ADR 0013 */
export const unbanContributor = createServerFn({ method: 'POST' })
    .validator((username: string) => username)
    .handler(({ data: username }) => changeBan('unban', username));
