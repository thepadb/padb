// A Park's Revision history, through the public API, for the Revisions section of its sheet. See ADR 0012 and ADR 0014
import type { Revision } from '@padb/api-client';
import { createServerFn } from '@tanstack/react-start';
import { api } from '@/lib/api';
import type { Page } from '@/lib/use-pages';

/** A page of the Park `id`'s Revisions, newest first, after the cursor `after`; null if it can't be had. */
export const getParkRevisions = createServerFn({ method: 'GET' })
    .validator((query: { id: string; after?: string }) => query)
    .handler(async ({ data: { id, after } }): Promise<Page<Revision> | null> => {
        const { data } = await api
            .GET('/v1/parks/{id}/revisions', { params: { path: { id }, query: { after } } })
            .catch(() => ({ data: undefined }));
        // The rest of the sheet still shows
        if (!data) return null;
        return { items: data.revisions, next: data.next };
    });
