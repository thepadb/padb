import { createFileRoute } from '@tanstack/react-router';
import type * as React from 'react';
import { pageHeading } from '@/components/text';
import { resetLinkLifetime, signInLinkLifetime } from '@/lib/account-messages';

/** What the emailed link does, and so what this page says about it, given the address it went to. */
const purposes = {
    verify: address => <>We've sent a link to {address}. Open it to verify your address, and you'll be signed in.</>,
    // These two read the same whether or not the address has an account, so they never tell anyone which do
    'sign-in': address => (
        <>
            If {address} has an account, we've sent it a link. Open it within {signInLinkLifetime.words} to sign in.
        </>
    ),
    reset: address => (
        <>
            If {address} has an account, we've sent it a link. Open it within {resetLinkLifetime.words} to choose a new
            password.
        </>
    ),
} satisfies Record<string, (address: React.ReactNode) => React.ReactNode>;

type Purpose = keyof typeof purposes;

type Search = { email?: string; for?: Purpose };

export const Route = createFileRoute('/check-your-email')({
    validateSearch: (search: Record<string, unknown>): Search => ({
        email: typeof search.email === 'string' ? search.email : undefined,
        for:
            typeof search.for === 'string' && Object.hasOwn(purposes, search.for) ? (search.for as Purpose) : undefined,
    }),
    head: () => ({ meta: [{ title: 'Check your email - Parks & Attractions Database' }] }),
    component: CheckYourEmailPage,
});

function CheckYourEmailPage() {
    const { email, for: purpose = 'verify' } = Route.useSearch();
    const address = email ? <strong className="text-foreground">{email}</strong> : 'your email address';
    return (
        <>
            <h1 className={pageHeading}>Check your email</h1>
            <p className="mt-2 max-w-prose text-muted-foreground">{purposes[purpose](address)}</p>
        </>
    );
}
