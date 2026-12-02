// Better Auth's endpoints from the browser, on the website's own origin. See ADR 0013
import { passkeyClient } from '@better-auth/passkey/client';
import { magicLinkClient } from 'better-auth/client/plugins';
import { createAuthClient } from 'better-auth/react';

export const authClient = createAuthClient({ plugins: [magicLinkClient(), passkeyClient()] });
