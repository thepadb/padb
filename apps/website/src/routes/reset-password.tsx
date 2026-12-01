// Choosing a new password, from the link /forgot-password emails. See ADR 0013
import { createFileRoute, Link } from '@tanstack/react-router';
import { cn } from 'cn';
import { useState } from 'react';
import { AccountAlert, AccountForm } from '@/components/account-form';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import { linkUnusable, tooManyTries } from '@/lib/account-messages';
import { authClient } from '@/lib/auth-client';

// Better Auth sets one or the other when it sends the link's opener here
type Search = { token?: string; error?: string };

export const Route = createFileRoute('/reset-password')({
    validateSearch: (search: Record<string, unknown>): Search => ({
        token: typeof search.token === 'string' ? search.token : undefined,
        error: typeof search.error === 'string' ? search.error : undefined,
    }),
    head: () => ({
        meta: [
            { title: 'Choose a new password - Parks & Attractions Database' },
            // The token is in this page's address, so it is never sent on to anywhere it links
            { name: 'referrer', content: 'no-referrer' },
        ],
    }),
    component: ResetPasswordPage,
});

function ResetPasswordPage() {
    const { token, error } = Route.useSearch();
    const [changed, setChanged] = useState(false);
    // Used up, out of date, or opened without its token
    const [unusable, setUnusable] = useState(!token || !!error);
    return (
        <>
            <h1 className={pageHeading}>Choose a new password</h1>
            {changed ? (
                <p className="mt-2 max-w-prose text-muted-foreground">
                    Your password has changed.{' '}
                    <Link to="/sign-in" className={cn(textLink, touchTarget)}>
                        Sign in with it
                    </Link>
                </p>
            ) : unusable ? (
                <>
                    <AccountAlert className="mt-4">{linkUnusable}</AccountAlert>
                    <p className="mt-2">
                        <Link to="/forgot-password" className={cn(textLink, touchTarget)}>
                            Ask for a new link
                        </Link>
                    </p>
                </>
            ) : (
                <AccountForm
                    action="Choose a new password"
                    email={false}
                    password="new"
                    passwordLabel="New password"
                    submit={async ({ password }) => {
                        const { error } = await authClient.resetPassword({ newPassword: password, token });
                        if (error?.status === 429) return tooManyTries;
                        if (error) setUnusable(true);
                        else setChanged(true);
                    }}
                />
            )}
        </>
    );
}
