// Deleting a person's account: their Contributor anonymised, then their Better Auth user deleted. See ADR 0013
import { createServerFn } from '@tanstack/react-start';
import { getRequestHeaders } from '@tanstack/react-start/server';
import { auth } from '@/lib/auth.server';
import { signedInRecently } from '@/lib/fresh-session';
import { internalApiAs, reached } from '@/lib/internal-api.server';

/**
 * Deletes the signed-in person's account, returning nothing once done, or why not, in words for a person.
 *
 * The API anonymises their Contributor first, then their Better Auth user goes, with its email, password, passkeys and
 * sessions. Done in that order, a failure part way leaves nothing identifying them, and they can try again while still
 * signed in: from settings, or, once a reload finds them with no Contributor, from the welcome page. Anonymising again
 * afterwards catches a Contributor made by onboarding in another tab meanwhile. Better Auth's own delete route stays
 * off, so no account is ever deleted with its Contributor still named.
 *
 * Only from a session made within Better Auth's `freshAge` (a day), checked before anything changes, so an old or
 * stolen session can't delete the account; `signInAgain` says to sign in again first.
 */
export const deleteAccount = createServerFn({ method: 'POST' }).handler(
    async (): Promise<{ failure: string; signInAgain?: true } | undefined> => {
        const caller = await internalApiAs(getRequestHeaders());
        if (!caller) return { failure: 'Sign in again, then delete your account.' };
        const context = await auth.$context;
        if (!signedInRecently(new Date(caller.session.session.createdAt), context.sessionConfig.freshAge)) {
            return {
                failure: 'You signed in over a day ago. Sign in again, then delete your account.',
                signInAgain: true,
            };
        }
        const anonymise = () => reached('delete a Contributor', caller.api.DELETE('/contributors/me'));
        const somethingWrong = { failure: 'Something went wrong. Try again.' };
        const answer = await anonymise();
        if (!answer || answer.error) return somethingWrong;
        try {
            await context.internalAdapter.deleteUser(caller.session.user.id);
        } catch (error) {
            console.error('Could not delete a Better Auth user after anonymising their Contributor:', error);
            return somethingWrong;
        }
        // Their token outlives their user, so the API still takes it; nothing is left to retry from if this fails
        const again = await anonymise();
        if (!again || again.error)
            console.error("Could not anonymise a deleted account's Contributor again:", again?.error);
        return undefined;
    },
);
