// Who is signed in, read on the server from the request's session cookie. See ADR 0013
import { createServerFn } from '@tanstack/react-start';
import { getRequestHeaders } from '@tanstack/react-start/server';
import { signupsOpen } from '@/lib/auth.server';
import { internalApiAs } from '@/lib/internal-api.server';
import { termsVersion } from '@/lib/terms';
import { type MyContributorAnswer, termsOutdatedFrom, usernameFrom, type Viewer } from '@/lib/viewer';

export const getViewer = createServerFn({ method: 'GET' }).handler(async (): Promise<Viewer> => {
    const caller = await internalApiAs(getRequestHeaders());
    if (!caller) return null;
    let answer: MyContributorAnswer;
    try {
        const { data, response } = await caller.api.GET('/contributors/me');
        answer = {
            status: response.status,
            username: data?.username,
            termsVersion: data?.terms_version,
            role: data?.role,
        };
    } catch {
        answer = 'unreachable';
    }
    if (answer === 'unreachable' || (answer.status !== 200 && answer.status !== 404)) {
        // Logged, not thrown: a page someone can read signed out shouldn't fail for being signed in
        console.error('The internal API could not say who is signed in:', answer);
    }
    return {
        email: caller.session.user.email,
        username: usernameFrom(answer),
        termsOutdated: termsOutdatedFrom(answer, termsVersion),
        role: answer === 'unreachable' ? undefined : answer.role,
    };
});

/** Whether the sign-up page offers a form, or says sign-ups are closed. */
export const getSignupsOpen = createServerFn({ method: 'GET' }).handler(async () => signupsOpen);
