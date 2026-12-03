// The signed-in Contributor's own Revisions, through the internal API: for "Your Revisions" in settings, and the notice
// on a sheet they have Pending Revisions for. See ADR 0012 and ADR 0013
import type { MyRevision } from '@padb/api-client/internal';
import { createServerFn } from '@tanstack/react-start';
import { getRequestHeaders } from '@tanstack/react-start/server';
import { internalApiAs, reached } from '@/lib/internal-api.server';
import type { Page } from '@/lib/use-pages';

/** A client for the internal API acting as the signed-in Contributor. */
type InternalApi = NonNullable<Awaited<ReturnType<typeof internalApiAs>>>['api'];

/** How many of the caller's Revisions of the record `id` are Pending, from the page after `after` on; none if unknown. */
async function countPending(api: InternalApi, id: string, after?: string): Promise<number> {
    const answer = await reached(
        'list your Pending Revisions',
        // The API's largest page, so the fewest requests
        api.GET('/contributors/me/revisions', {
            params: { query: { record_id: id, state: 'pending', limit: 100, after } },
        }),
    );
    // A notice left out never stops the sheet showing
    if (!answer?.data) return 0;
    const { revisions, next } = answer.data;
    // Pages follow one another by cursor, so are counted in turn
    return revisions.length + (next ? await countPending(api, id, next) : 0);
}

/** How many Pending Revisions the signed-in Contributor has for the record `id`; none when signed out or unknown. */
export const getMyPendingCount = createServerFn({ method: 'GET' })
    .validator((id: string) => id)
    .handler(async ({ data: id }): Promise<number> => {
        const caller = await internalApiAs(getRequestHeaders());
        return caller ? countPending(caller.api, id) : 0;
    });

/** A page of the signed-in Contributor's Revisions, newest first, after the cursor given; null if it can't be had. */
export const getMyRevisions = createServerFn({ method: 'GET' })
    .validator((after: string | undefined) => after)
    .handler(async ({ data: after }): Promise<Page<MyRevision> | null> => {
        const caller = await internalApiAs(getRequestHeaders());
        if (!caller) return null;
        const answer = await reached(
            'list your Revisions',
            caller.api.GET('/contributors/me/revisions', { params: { query: { after } } }),
        );
        if (!answer?.data) return null;
        return { items: answer.data.revisions, next: answer.data.next };
    });
