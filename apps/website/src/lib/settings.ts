// Changing a Contributor's username from settings, through the internal API. See ADR 0013
import { createServerFn } from '@tanstack/react-start';
import { getRequestHeaders } from '@tanstack/react-start/server';
import { internalApiAs, reached } from '@/lib/internal-api.server';
import type { UsernameFailure } from '@/lib/username';

export const changeUsername = createServerFn({ method: 'POST' })
    .validator((data: { username: string }) => data)
    .handler(async ({ data }): Promise<UsernameFailure> => {
        const caller = await internalApiAs(getRequestHeaders());
        if (!caller) return { failure: 'Sign in again, then change your username.' };
        const somethingWrong = { failure: 'Something went wrong. Try again.' };
        const answer = await reached(
            'change a username',
            caller.api.PATCH('/contributors/me', { body: { username: data.username } }),
        );
        if (!answer) return somethingWrong;
        const { error, response } = answer;
        if (!error) return undefined;
        if (error.field === 'username') return { username: error.error };
        // Not onboarded, on old terms, or banned, each saying so
        if (response.status === 403) return { failure: error.error };
        return somethingWrong;
    });
