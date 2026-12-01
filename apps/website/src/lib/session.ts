// Who is signed in, read on the server from the request's session cookie. See ADR 0013
import { createServerFn } from '@tanstack/react-start';
import { getRequestHeaders } from '@tanstack/react-start/server';
import { auth, signupsOpen } from '@/lib/auth.server';

/** The signed-in person as the website shows them, or null when signed out. */
export type Viewer = { email: string } | null;

export const getViewer = createServerFn({ method: 'GET' }).handler(async (): Promise<Viewer> => {
    const session = await auth.api.getSession({ headers: getRequestHeaders() });
    return session ? { email: session.user.email } : null;
});

/** Whether the sign-up page offers a form, or says sign-ups are closed. */
export const getSignupsOpen = createServerFn({ method: 'GET' }).handler(async () => signupsOpen);
