// A Contributor's public profile and their Revisions, through the public API, for their profile page. See ADR 0013
// and ADR 0014
import type { ContributorProfile, Revision } from '@padb/api-client';
import { createServerFn } from '@tanstack/react-start';
import { api } from '@/lib/api';
import type { Page } from '@/lib/use-pages';

/** The Contributor with `username`, or null if there is none. */
export const getContributorProfile = createServerFn({ method: 'GET' })
    .validator((username: string) => username)
    .handler(async ({ data: username }): Promise<ContributorProfile | null> => {
        const { data, response } = await api.GET('/v1/contributors/{username}', {
            params: { path: { username } },
        });
        if (response.status === 404) return null;
        if (!data) throw new Error(`The API answered ${response.status} for Contributor ${username}`);
        return data;
    });

/** A page of the Contributor `username`'s Revisions, newest first, after the cursor `after`; null if it can't be had */
export const getContributorRevisions = createServerFn({ method: 'GET' })
    .validator((query: { username: string; after?: string }) => query)
    .handler(async ({ data: { username, after } }): Promise<Page<Revision> | null> => {
        const { data } = await api
            .GET('/v1/contributors/{username}/revisions', { params: { path: { username }, query: { after } } })
            .catch(() => ({ data: undefined }));
        // The profile still shows
        if (!data) return null;
        return { items: data.revisions, next: data.next };
    });
