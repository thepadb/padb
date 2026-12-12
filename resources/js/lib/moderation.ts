// Banning, unbanning, changing roles, promoting and Demoting, as the signed-in Moderator or Admin. See ADR 0013
import { router } from '@inertiajs/react';
import { ban, change_role, demote, promote, unban } from '@/generated/routes/moderation';

const routes = { ban, unban, role: change_role, promote, demote };

/** Sends a moderation `action` on `username`, resolving to null once done, or why it failed. */
export type ModerationSend = (
    username: string,
    action: keyof typeof routes,
    data?: Record<string, string>,
) => Promise<string | null>;

export const somethingWentWrong = 'Something went wrong. Try again.';

/** Posts it, keeping the page's state and scroll, so the controls can say what happened. */
export const postModeration: ModerationSend = (username, action, data = {}) =>
    new Promise(resolve => {
        let done = false;
        router.post(routes[action].url({ username }), data, {
            preserveScroll: true,
            preserveState: true,
            onSuccess: () => {
                done = true;
            },
            onFinish: () => resolve(done ? null : somethingWentWrong),
        });
    });
