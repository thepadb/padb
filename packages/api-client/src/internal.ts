// Typed client for the internal PADB API, for the website's server and tests only; regenerate with `just generate`.
import createClient from 'openapi-fetch';
import type { paths } from './internal.gen';

export function createInternalApiClient(baseUrl: string) {
    return createClient<paths>({ baseUrl });
}
