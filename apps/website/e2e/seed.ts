import type { Area, NameHistoryEntry, Park, StatusHistoryEntry } from '@padb/api-client';
import { createInternalApiClient } from '@padb/api-client/internal';
import { internalApiUrl } from './servers';

const internalApi = createInternalApiClient(internalApiUrl);

export type SeedPark = {
    name: string;
    country: string;
    status_history?: Array<StatusHistoryEntry>;
    /** Names before `name`, which is added as the last entry */
    name_history?: Array<NameHistoryEntry>;
    areas?: Array<Pick<Area, 'name'>>;
};

/** Adds a Park through the internal API, as Contributors' edits will. Names get a suffix so parallel tests never clash. */
export async function addPark(park: SeedPark): Promise<Park> {
    const { data, error, response } = await internalApi.POST('/parks', {
        // A Park's name is the last entry of its Name History. See ADR 0018
        body: {
            country: park.country,
            status_history: park.status_history,
            name_history: [
                ...(park.name_history ?? []),
                { name: `${park.name} ${crypto.randomUUID().slice(0, 8)}`, first_used: null },
            ],
            areas: park.areas,
        },
    });
    if (!data) {
        throw new Error(`The internal API answered ${response.status}: ${JSON.stringify(error)}`);
    }
    // openapi-fetch drops keys typed only as null from responses, so `resort` is put back. See ADR 0009
    return { ...data, resort: null };
}
