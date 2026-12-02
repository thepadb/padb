// Accepting changed contributor terms, for a Contributor who accepted an older version, through the internal API.
// See ADR 0013
import { createServerFn } from '@tanstack/react-start';
import { getRequestHeaders } from '@tanstack/react-start/server';
import { internalApiAs, reached } from '@/lib/internal-api.server';

/** Nothing once accepted, or why not, in words for a person. */
export const acceptTerms = createServerFn({ method: 'POST' })
    .validator((data: { termsVersion: string }) => data)
    .handler(async ({ data }): Promise<{ failure: string } | undefined> => {
        const caller = await internalApiAs(getRequestHeaders());
        if (!caller) return { failure: 'Sign in again, then accept the terms.' };
        const somethingWrong = { failure: 'Something went wrong. Try again.' };
        const answer = await reached(
            'accept the contributor terms',
            caller.api.POST('/contributors/me/terms', { body: { terms_version: data.termsVersion } }),
        );
        if (!answer) return somethingWrong;
        const { error, response } = answer;
        if (!error) return undefined;
        // Terms changed again since the page loaded, or not onboarded, each saying so
        if (response.status === 403 || response.status === 422) return { failure: error.error };
        return somethingWrong;
    });
