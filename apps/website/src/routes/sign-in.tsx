import { createFileRoute, Link, useRouter } from '@tanstack/react-router';
import { cn } from 'cn';
import { AccountForm } from '@/components/account-form';
import { pageHeading, quietNote, textLink, touchTarget } from '@/components/text';
import { failureMessage } from '@/lib/account-messages';
import { authClient } from '@/lib/auth-client';
import { pathOnThisSite } from '@/lib/redirect';

type Search = { redirect?: string };

export const Route = createFileRoute('/sign-in')({
    validateSearch: (search: Record<string, unknown>): Search => ({ redirect: pathOnThisSite(search.redirect) }),
    head: () => ({ meta: [{ title: 'Sign in - Parks & Attractions Database' }] }),
    component: SignInPage,
});

function SignInPage() {
    const { redirect } = Route.useSearch();
    const router = useRouter();
    return (
        <>
            <h1 className={pageHeading}>Sign in</h1>
            <AccountForm
                action="Sign in"
                password="current"
                submit={async ({ email, password }) => {
                    const { error } = await authClient.signIn.email({ email, password });
                    if (error) {
                        if (error.status === 403) {
                            return "Verify your email first: we've sent you a new link.";
                        }
                        return failureMessage(error, "That email and password don't match.");
                    }
                    await router.invalidate();
                    await router.navigate({ to: redirect ?? '/' });
                }}
            />
            {/* Spaced so each is a 24px target on desktop too */}
            <ul className="mt-4 grid justify-items-start gap-1 text-sm lg:gap-2">
                <li>
                    <Link to="/forgot-password" className={cn(textLink, touchTarget)}>
                        Forgot your password?
                    </Link>
                </li>
                <li>
                    <Link to="/sign-in-link" search={{ redirect }} className={cn(textLink, touchTarget)}>
                        Email me a sign-in link
                    </Link>
                </li>
            </ul>
            <p className={cn(quietNote, 'mt-8')}>
                New to PADB?{' '}
                <Link to="/sign-up" className={cn(textLink, touchTarget)}>
                    Sign up
                </Link>
            </p>
        </>
    );
}
