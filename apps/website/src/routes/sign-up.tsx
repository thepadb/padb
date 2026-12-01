import { createFileRoute, Link, useNavigate } from '@tanstack/react-router';
import { cn } from 'cn';
import { AccountForm } from '@/components/account-form';
import { pageHeading, quietNote, textLink, touchTarget } from '@/components/text';
import { authClient } from '@/lib/auth-client';
import { getSignupsOpen } from '@/lib/session';

export const Route = createFileRoute('/sign-up')({
    loader: () => getSignupsOpen(),
    head: () => ({ meta: [{ title: 'Sign up - Parks & Attractions Database' }] }),
    component: SignUpPage,
});

function SignUpPage() {
    const open = Route.useLoaderData();
    const navigate = useNavigate();
    return (
        <>
            <h1 className={pageHeading}>Sign up</h1>
            {open ? (
                <>
                    <p className="mt-2 text-muted-foreground">
                        Sign up with your email address. We'll send you a link to verify it before you sign in.
                    </p>
                    <AccountForm
                        action="Sign up"
                        password="new"
                        submit={async ({ email, password }) => {
                            const { error } = await authClient.signUp.email({
                                email,
                                password,
                                name: '',
                                callbackURL: '/',
                            });
                            if (error) {
                                return error.status === 403
                                    ? 'Sign-ups are closed.'
                                    : (error.message ?? 'Something went wrong. Try again.');
                            }
                            await navigate({ to: '/check-your-email', search: { email } });
                        }}
                    />
                </>
            ) : (
                <p className="mt-2 text-muted-foreground">
                    Sign-ups are closed for now, while we build review of edits. They'll open once anyone's edits can be
                    checked before they go live.
                </p>
            )}
            <p className={cn(quietNote, 'mt-8')}>
                Already signed up?{' '}
                <Link to="/sign-in" className={cn(textLink, touchTarget)}>
                    Sign in
                </Link>
            </p>
        </>
    );
}
