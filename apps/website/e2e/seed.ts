import { execFile } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import type { Area, NameHistoryEntry, Park, StatusHistoryEntry } from '@padb/api-client';
import type { NewPark } from '@padb/api-client/internal';
import { databaseUrl } from './servers';

/** The API binary, built by the Playwright config's `cargo run` before any test starts. */
const apiBinary = fileURLToPath(new URL('../../../target/debug/padb-api', import.meta.url));

/** Saves `body` as the system Contributor through `padb-api system`, never over HTTP. See ADR 0014 */
function saveAsSystem(args: Array<string>, body: unknown): Promise<string> {
    return new Promise((resolve, reject) => {
        const child = execFile(
            apiBinary,
            ['system', ...args],
            { env: { ...process.env, DATABASE_URL: databaseUrl } },
            (error, stdout, stderr) =>
                error ? reject(new Error(`padb-api system failed: ${stderr}`)) : resolve(stdout),
        );
        child.stdin?.end(JSON.stringify(body));
    });
}

export type SeedPark = {
    name: string;
    country: string;
    status_history?: Array<StatusHistoryEntry>;
    /** Names before `name`, which is added as the last entry */
    name_history?: Array<NameHistoryEntry>;
    areas?: Array<Pick<Area, 'name'>>;
};

/** Adds a Park as the system Contributor, as imports will. Names get a suffix so parallel tests never clash. */
export async function addPark(park: SeedPark): Promise<Park> {
    // A Park's name is the last entry of its Name History. See ADR 0018
    const body: NewPark = {
        country: park.country,
        status_history: park.status_history,
        name_history: [
            ...(park.name_history ?? []),
            { name: `${park.name} ${crypto.randomUUID().slice(0, 8)}`, first_used: null },
        ],
        areas: park.areas,
    };
    return JSON.parse(await saveAsSystem(['create-park'], body));
}
