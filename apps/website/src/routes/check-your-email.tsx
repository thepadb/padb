import { createFileRoute } from '@tanstack/react-router';
import { pageHeading } from '@/components/text';

type Search = { email?: string };

export const Route = createFileRoute('/check-your-email')({
    validateSearch: (search: Record<string, unknown>): Search => ({
        email: typeof search.email === 'string' ? search.email : undefined,
    }),
    head: () => ({ meta: [{ title: 'Check your email - Parks & Attractions Database' }] }),
    component: CheckYourEmailPage,
});

function CheckYourEmailPage() {
    const { email } = Route.useSearch();
    return (
        <>
            <h1 className={pageHeading}>Check your email</h1>
            <p className="mt-2 max-w-prose text-muted-foreground">
                We've sent a link to{' '}
                {email ? <strong className="text-foreground">{email}</strong> : 'your email address'}. Open it to verify
                your address, and you'll be signed in.
            </p>
        </>
    );
}
