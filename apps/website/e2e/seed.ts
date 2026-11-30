import type { Area, NameHistoryEntry, Park, StatusHistoryEntry } from '@padb/api-client';
import { internalApiUrl } from './servers';

export type NewPark = {
    name: string;
    country: string;
    status_history?: Array<StatusHistoryEntry>;
    /** Names before `name`, which is added as the last entry */
    name_history?: Array<NameHistoryEntry>;
    areas?: Array<Pick<Area, 'name'>>;
};

/** Adds a Park through the internal API, as Contributors' edits will. Names get a suffix so parallel tests never clash. */
export async function addPark(park: NewPark): Promise<Park> {
    const response = await fetch(`${internalApiUrl}/parks`, {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        // A Park's name is the last entry of its Name History. See ADR 0018
        body: JSON.stringify({
            country: park.country,
            status_history: park.status_history,
            name_history: [
                ...(park.name_history ?? []),
                { name: `${park.name} ${crypto.randomUUID().slice(0, 8)}`, first_used: null },
            ],
            areas: park.areas,
        }),
    });
    if (!response.ok) {
        throw new Error(`The internal API answered ${response.status}: ${await response.text()}`);
    }
    return response.json();
}
