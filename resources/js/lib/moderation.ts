// Banning, unbanning, changing roles, promoting, Demoting and blocking API keys, as the signed-in Moderator or Admin. See ADR 0013
import { router } from '@inertiajs/react';
import {
    ban,
    block_api_key,
    change_role,
    demote,
    promote,
    unban,
    unblock_api_key,
} from '@/generated/routes/moderation';

const routes = { ban, unban, role: change_role, promote, demote };

/** Sends a moderation `action` on `username`, resolving to null once done, or why it failed. */
export type ModerationSend = (
    username: string,
    action: keyof typeof routes,
    data?: Record<string, string>,
) => Promise<string | null>;

export const somethingWentWrong = 'Something went wrong. Try again.';

/** Keeps the page's state and scroll, so the controls can say what happened. */
function post(url: string, data: Record<string, string> = {}) {
    return new Promise<string | null>(resolve => {
        let done = false;
        router.post(url, data, {
            preserveScroll: true,
            preserveState: true,
            onSuccess: () => {
                done = true;
            },
            onFinish: () => resolve(done ? null : somethingWentWrong),
        });
    });
}

export const postModeration: ModerationSend = (username, action, data) => post(routes[action].url({ username }), data);

export const setApiKeyBlocked = (username: string, apiKey: string, blocked: boolean) =>
    post((blocked ? block_api_key : unblock_api_key).url({ username, api_key: apiKey }));
