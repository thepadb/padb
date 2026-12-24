import { execFile, execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import type {
    AreaResource,
    NameHistoryEntryResource,
    ParkResource,
    StatusHistoryEntryResource,
} from '@/generated/types';

const appBinary = fileURLToPath(new URL('../target/debug/padb', import.meta.url));
const dbPort = process.env.DB_PORT ?? '55432';
const databaseUrl = process.env.DATABASE_URL ?? `postgres://padb_app:padb@127.0.0.1:${dbPort}/padb`;

export function deletePark(record: string, username: string, reason: string) {
    execFileSync(appBinary, ['delete-park', record, '--as', username, '--reason', reason], {
        env: { ...process.env, APP_ENV: 'testing', DATABASE_URL: databaseUrl },
    });
}

/** Runs a moderation command (`set-role`, `promote`, `demote`, `ban`, `unban`), as the system Contributor. */
export function moderate(args: Array<string>) {
    execFileSync(appBinary, args, { env: { ...process.env, APP_ENV: 'testing', DATABASE_URL: databaseUrl } });
}

export function setReviewFixture(
    username: string,
    role: 'contributor' | 'trusted_contributor' | 'moderator' | 'admin',
    passed: boolean,
) {
    fixtureSql(
        "UPDATE users SET role = :'role', review_passed_at = CASE WHEN :'passed'::boolean THEN now() END WHERE username = :'username';",
        { username, role, passed: String(passed) },
    );
}

export function fixtureSql(sql: string, variables: Record<string, string>) {
    const local = process.env.DATABASE_URL || process.env.DB_PORT;
    return execFileSync(
        local ? 'psql' : 'docker',
        [
            ...(local
                ? ['-d', databaseUrl]
                : ['compose', '-f', 'compose.yml', 'exec', '-T', 'db', 'psql', '-U', 'padb_app', '-d', 'padb']),
            '-At',
            '-v',
            'ON_ERROR_STOP=1',
            ...Object.entries(variables).flatMap(([key, value]) => ['-v', `${key}=${value}`]),
        ],
        {
            input: sql,
            encoding: 'utf8',
        },
    ).trim();
}

type SeedPayload = {
    country: string;
    status_history?: Array<StatusHistoryEntryResource>;
    name_history: Array<NameHistoryEntryResource>;
    areas?: Array<Pick<AreaResource, 'name'>>;
};

function runSeedParks(parks: Array<SeedPayload>): Promise<Array<ParkResource>> {
    return new Promise((resolve, reject) => {
        const child = execFile(
            appBinary,
            ['seed:parks'],
            { env: { ...process.env, APP_ENV: 'testing', DATABASE_URL: databaseUrl } },
            (error, stdout, stderr) => {
                if (error) {
                    reject(new Error(`padb seed:parks failed: ${stderr || error.message}`));
                    return;
                }
                try {
                    resolve(JSON.parse(stdout) as Array<ParkResource>);
                } catch (parseError) {
                    reject(new Error(`padb seed:parks output was not JSON: ${stdout}\n${String(parseError)}`));
                }
            },
        );
        child.stdin?.end(JSON.stringify(parks));
    });
}

let batch: Array<{ park: SeedPayload; resolve: (park: ParkResource) => void; reject: (error: unknown) => void }> = [];

function save(park: SeedPayload): Promise<ParkResource> {
    return new Promise((resolve, reject) => {
        if (batch.length === 0) {
            setTimeout(async () => {
                const sending = batch;
                batch = [];
                try {
                    const saved = await runSeedParks(sending.map(waiting => waiting.park));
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
    status_history?: Array<StatusHistoryEntryResource>;
    /** Names before `name`, which is added as the last entry */
    name_history?: Array<NameHistoryEntryResource>;
    areas?: Array<Pick<AreaResource, 'name'>>;
};

/** Adds a Park for E2E testing. Names get a suffix so parallel tests never clash. */
export async function addPark(park: SeedPark): Promise<ParkResource> {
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
