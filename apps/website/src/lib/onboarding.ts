// Onboarding: a signed-in person chooses a username and accepts the contributor terms, creating their Contributor
// through the internal API. See ADR 0013
import { createServerFn } from '@tanstack/react-start';
import { getRequestHeaders } from '@tanstack/react-start/server';
import { internalApiAs } from '@/lib/internal-api.server';

/** What the welcome page sends: the chosen username, and the version of the terms accepted. */
type OnboardingChoice = { username: string; termsVersion: string };

/** Nothing once onboarded, or what went wrong: beside the username when it's at fault, otherwise above the button. */
export type OnboardingFailure = { username: string } | { failure: string } | undefined;

export const onboard = createServerFn({ method: 'POST' })
    .validator((data: OnboardingChoice) => data)
    .handler(async ({ data }): Promise<OnboardingFailure> => {
        const caller = await internalApiAs(getRequestHeaders());
        if (!caller) return { failure: 'Sign in again, then choose your username.' };
        const { error, response } = await caller.api.POST('/contributors', {
            body: { username: data.username, terms_version: data.termsVersion },
        });
        if (!error) return undefined;
        if (error.field === 'username') return { username: error.error };
        if (response.status === 409 || response.status === 422) return { failure: error.error };
        return { failure: 'Something went wrong. Try again.' };
    });
