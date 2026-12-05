// Typed client for the public PADB API; regenerate with `just generate`.
import createClient from 'openapi-fetch';
import type { components, paths } from './schema.gen';

export type Area = components['schemas']['Area'];
export type ContributorProfile = components['schemas']['ContributorProfile'];
export type NameHistoryEntry = components['schemas']['NameHistoryEntry'];
export type Park = components['schemas']['Park'];
export type Revision = components['schemas']['Revision'];
export type RevisionState = components['schemas']['RevisionState'];
export type Role = components['schemas']['Role'];
export type Status = components['schemas']['Status'];
export type StatusHistoryEntry = components['schemas']['StatusHistoryEntry'];

export function createApiClient(baseUrl: string) {
    return createClient<paths>({ baseUrl });
}
