// Signing in with a link emailed to an existing account; it never makes one. See ADR 0013
import { createFileRoute, Link, useNavigate } from '@tanstack/react-router';
import { cn } from 'cn';
import { AccountAlert, AccountForm } from '@/components/account-form';
import { pageHeading, quietNote, textLink, touchTarget } from '@/components/text';
import { failureMessage, linkUnusable } from '@/lib/account-messages';
import { authClient } from '@/lib/auth-client';
import { pathOnThisSite } from '@/lib/redirect';

type Search = { redirect?: string; error?: string };

export const Route = createFileRoute('/sign-in-link')({
    validateSearch: (search: Record<string, unknown>): Search => ({
        redirect: pathOnThisSite(search.redirect),
        // Set by Better Auth, naming why, when an emailed link can't sign anyone in
        error: typeof search.error === 'string' ? search.error : undefined,
    }),
    head: () => ({ meta: [{ title: 'Email me a sign-in link - Parks & Attractions Database' }] }),
    component: SignInLinkPage,
});

function SignInLinkPage() {
    const { redirect, error } = Route.useSearch();
    const navigate = useNavigate();
    return (
        <>
            <h1 className={pageHeading}>Email me a sign-in link</h1>
            {error && <AccountAlert className="mt-4">{linkUnusable}</AccountAlert>}
            <p className="mt-2 max-w-prose text-muted-foreground">
                We'll email you a link that signs you in, so you don't need your password.
            </p>
            <AccountForm
                action="Email me a link"
                submit={async ({ email }) => {
                    const { error } = await authClient.signIn.magicLink({
                        email,
                        callbackURL: redirect ?? '/',
                        // Back here, with `error` set, from a link that's used up
                        errorCallbackURL: '/sign-in-link',
                    });
                    if (error) return failureMessage(error);
                    await navigate({ to: '/check-your-email', search: { email, for: 'sign-in' } });
                }}
            />
            <p className={cn(quietNote, 'mt-8')}>
                Know your password?{' '}
                <Link to="/sign-in" search={{ redirect }} className={cn(textLink, touchTarget)}>
                    Sign in with it
                </Link>
            </p>
        </>
    );
}
