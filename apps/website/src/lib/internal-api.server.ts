// The internal API, as the signed-in person: their short-lived token goes with every request. Server only. See ADR 0013
// and ADR 0014
import { createInternalApiClient } from '@padb/api-client/internal';
import { APIError } from 'better-auth/api';
import { auth } from '@/lib/auth.server';

// On the private network only, so its address never reaches the browser
const baseUrl = process.env.INTERNAL_API_URL ?? 'http://localhost:3001';

/** What `call` answered, or undefined when the internal API couldn't be reached, logged as failing to `what`. */
export async function reached<T>(what: string, call: Promise<T>): Promise<T | undefined> {
    try {
        return await call;
    } catch (error) {
        console.error(`The internal API could not ${what}:`, error);
        return undefined;
    }
}

/** A client for the internal API acting as whoever `headers`' session cookie belongs to, or null when signed out. */
export async function internalApiAs(headers: Headers) {
    const session = await auth.api.getSession({ headers });
    if (!session) return null;
    try {
        const { token } = await auth.api.getToken({ headers });
        return { session, api: createInternalApiClient(baseUrl, token) };
    } catch (error) {
        // Signed out since the session was read, e.g. by a sign-out still on its way when this page was asked for
        if (error instanceof APIError && error.status === 'UNAUTHORIZED') return null;
        throw error;
    }
}
