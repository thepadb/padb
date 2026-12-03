// Creating and editing Parks through the internal API, as the signed-in Contributor. See ADR 0013 and ADR 0014
import type { Status } from '@padb/api-client';
import type { ParkUpdate } from '@padb/api-client/internal';
import { createServerFn } from '@tanstack/react-start';
import { getRequestHeaders } from '@tanstack/react-start/server';
import { internalApiAs } from '@/lib/internal-api.server';
import { type ParkErrors, saveErrors } from '@/lib/park-save';
import type { PartialDate } from '@/lib/partial-date';

/** What `/parks/new` sends: the name, the Country's code, and the first Status with when it began, if known. */
type NewParkChoice = { name: string; country: string; status: Status | null; began: PartialDate | null };

/** As the API's own refusal of a missing token. */
const signedOut = saveErrors(401, undefined);

/**
 * What a save did: went `live`, giving what the page needs next; is `pending`, awaiting review, as a Contributor in
 * review's saves are (ADR 0013); or was refused, with `errors` saying why.
 */
export type SaveResult<Live> = { live: Live } | { pending: true } | { errors: ParkErrors };

/** Saves a new Park, live giving its ID and name for its address. A Pending one has no address until it's accepted. */
export const createPark = createServerFn({ method: 'POST' })
    .validator((data: NewParkChoice) => data)
    .handler(async ({ data }): Promise<SaveResult<{ id: string; name: string }>> => {
        if (!data.status && data.began) {
            return { errors: { status: 'Choose the Status that began then, or clear the date.' } };
        }
        const caller = await internalApiAs(getRequestHeaders());
        if (!caller) return { errors: signedOut };
        const {
            data: park,
            error,
            response,
        } = await caller.api.POST('/parks', {
            body: {
                // A Park's name is the last entry of its Name History. See ADR 0018
                name_history: [{ name: data.name, first_used: null }],
                country: data.country,
                status_history: data.status ? [{ status: data.status, began: data.began }] : [],
            },
        });
        if (!park) return { errors: saveErrors(response.status, error) };
        if (response.status === 202) return { pending: true };
        if (!('name' in park)) throw new Error(`The API answered ${response.status} with no Park`);
        return { live: { id: park.id, name: park.name } };
    });

/** Saves an update to a Park; the sheet reloads to show it, live or Pending. */
export const updatePark = createServerFn({ method: 'POST' })
    .validator((data: { id: string; update: ParkUpdate }) => data)
    .handler(async ({ data }): Promise<SaveResult<null>> => {
        const caller = await internalApiAs(getRequestHeaders());
        if (!caller) return { errors: signedOut };
        const { error, response } = await caller.api.PATCH('/parks/{id}', {
            params: { path: { id: data.id } },
            body: data.update,
        });
        if (error || !response.ok) return { errors: saveErrors(response.status, error) };
        return response.status === 202 ? { pending: true } : { live: null };
    });
