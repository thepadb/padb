// Better Auth's endpoints from the browser, on the website's own origin. See ADR 0013
import { createAuthClient } from 'better-auth/react';

export const authClient = createAuthClient();
