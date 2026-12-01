// Onboarding: a signed-in person chooses a username and accepts the contributor terms, creating their Contributor
// through the internal API. See ADR 0013
import { createServerFn } from '@tanstack/react-start';
import { getRequestHeaders } from '@tanstack/react-start/server';
import { internalApiAs, reached } from '@/lib/internal-api.server';
import type { UsernameFailure } from '@/lib/username';

/** What the welcome page sends: the chosen username, and the version of the terms accepted. */
type OnboardingChoice = { username: string; termsVersion: string };

export const onboard = createServerFn({ method: 'POST' })
    .validator((data: OnboardingChoice) => data)
    .handler(async ({ data }): Promise<UsernameFailure> => {
        const caller = await internalApiAs(getRequestHeaders());
        if (!caller) return { failure: 'Sign in again, then choose your username.' };
        const somethingWrong = { failure: 'Something went wrong. Try again.' };
        const answer = await reached(
            'onboard a Contributor',
            caller.api.POST('/contributors', {
                body: { username: data.username, terms_version: data.termsVersion },
            }),
        );
        if (!answer) return somethingWrong;
        const { error, response } = answer;
        if (!error) return undefined;
        if (error.field === 'username') return { username: error.error };
        if (response.status === 409 || response.status === 422) return { failure: error.error };
        return somethingWrong;
    });
