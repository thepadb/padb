// The website's server: Better Auth's tables are migrated before it serves anything, and a failure stops it starting.
// See ADR 0020
import handler, { createServerEntry } from '@tanstack/react-start/server-entry';
import { migrated } from '@/lib/auth.server';

await migrated;

export default createServerEntry({ fetch: request => handler.fetch(request) });
