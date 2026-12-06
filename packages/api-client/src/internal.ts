// Typed client for the internal PADB API, for the website's server and tests only; regenerate with `just generate`.
import createClient from 'openapi-fetch';
import type { components, paths } from './internal.gen';

export type Contributor = components['schemas']['Contributor'];
export type ErrorBody = components['schemas']['ErrorBody'];
export type Moderation = components['schemas']['Moderation'];
export type NewPark = components['schemas']['NewPark'];
export type ParkUpdate = components['schemas']['ParkUpdate'];
export type Revision = components['schemas']['Revision'];
export type RevisionForReview = components['schemas']['RevisionForReview'];
export type RevisionState = components['schemas']['RevisionState'];
export type Role = components['schemas']['Role'];

/** A client sending `token`, a Better Auth JWT, with every request, when one is given. See ADR 0013 */
export function createInternalApiClient(baseUrl: string, token?: string) {
    return createClient<paths>({ baseUrl, headers: token ? { Authorization: `Bearer ${token}` } : undefined });
}
