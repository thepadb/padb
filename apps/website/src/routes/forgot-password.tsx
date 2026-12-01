// Asking for a link, emailed, to choose a new password. See ADR 0013
import { createFileRoute, useNavigate } from '@tanstack/react-router';
import { AccountForm } from '@/components/account-form';
import { pageHeading } from '@/components/text';
import { failureMessage } from '@/lib/account-messages';
import { authClient } from '@/lib/auth-client';

export const Route = createFileRoute('/forgot-password')({
    head: () => ({ meta: [{ title: 'Forgot your password - Parks & Attractions Database' }] }),
    component: ForgotPasswordPage,
});

function ForgotPasswordPage() {
    const navigate = useNavigate();
    return (
        <>
            <h1 className={pageHeading}>Forgot your password?</h1>
            <p className="mt-2 max-w-prose text-muted-foreground">We'll email you a link to choose a new one.</p>
            <AccountForm
                action="Reset my password"
                submit={async ({ email }) => {
                    const { error } = await authClient.requestPasswordReset({ email, redirectTo: '/reset-password' });
                    if (error) return failureMessage(error);
                    await navigate({ to: '/check-your-email', search: { email, for: 'reset' } });
                }}
            />
        </>
    );
}
