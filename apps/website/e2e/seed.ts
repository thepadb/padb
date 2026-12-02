import { execFile } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import type { Area, NameHistoryEntry, Park, StatusHistoryEntry } from '@padb/api-client';
import type { NewPark } from '@padb/api-client/internal';
import { databaseUrl } from './servers';

/** The API binary, built by the Playwright config's `cargo run` before any test starts. */
const apiBinary = fileURLToPath(new URL('../../../target/debug/padb-api', import.meta.url));

/** Runs the API binary with `args` against the e2e database, sending it `input`, returning what it printed. */
function runApi(args: Array<string>, input = ''): Promise<string> {
    return new Promise((resolve, reject) => {
        const child = execFile(
            apiBinary,
            args,
            { env: { ...process.env, DATABASE_URL: databaseUrl } },
            (error, stdout, stderr) =>
                error ? reject(new Error(`padb-api ${args[0]} failed: ${stderr}`)) : resolve(stdout),
        );
        child.stdin?.end(input);
    });
}

/** Saves `parks` in turn as the system Contributor through `padb-api system`, never over HTTP. See ADR 0014 */
async function createAsSystem(parks: Array<NewPark>): Promise<Array<Park>> {
    return JSON.parse(await runApi(['system', 'create-park'], JSON.stringify(parks)));
}

/** Parks asked for since the last batch was sent, each with what to do once it's saved. */
let batch: Array<{ park: NewPark; resolve: (park: Park) => void; reject: (error: unknown) => void }> = [];

/** Sends every Park asked for in the same turn to one `padb-api system`, so dozens added together cost one process. */
function save(park: NewPark): Promise<Park> {
    return new Promise((resolve, reject) => {
        if (batch.length === 0) {
            setTimeout(async () => {
                const sending = batch;
                batch = [];
                try {
                    const saved = await createAsSystem(sending.map(waiting => waiting.park));
                    for (const [index, waiting] of sending.entries()) waiting.resolve(saved[index]);
                } catch (error) {
                    for (const waiting of sending) waiting.reject(error);
                }
            });
        }
        batch.push({ park, resolve, reject });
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
    return save({
        country: park.country,
        status_history: park.status_history,
        // A Park's name is the last entry of its Name History. See ADR 0018
        name_history: [
            ...(park.name_history ?? []),
            { name: `${park.name} ${crypto.randomUUID().slice(0, 8)}`, first_used: null },
        ],
        areas: park.areas,
    });
}

/** Runs `padb-api admin` with `args`, as the maintainer would, e.g. `['ban', username]`. */
export async function admin(args: Array<string>): Promise<void> {
    await runApi(['admin', ...args]);
}
