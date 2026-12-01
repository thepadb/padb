import { createFileRoute, Link, useRouter } from '@tanstack/react-router';
import { cn } from 'cn';
import { AccountForm } from '@/components/account-form';
import { pageHeading, quietNote, textLink, touchTarget } from '@/components/text';
import { authClient } from '@/lib/auth-client';

type Search = { redirect?: string };

export const Route = createFileRoute('/sign-in')({
    // Only a path on this site, so a link can't send someone elsewhere after signing in
    validateSearch: (search: Record<string, unknown>): Search => ({
        redirect:
            typeof search.redirect === 'string' && search.redirect.startsWith('/') && !search.redirect.startsWith('//')
                ? search.redirect
                : undefined,
    }),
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
                submit={async (email, password) => {
                    const { error } = await authClient.signIn.email({ email, password });
                    if (error) {
                        if (error.status === 403) {
                            return 'Verify your email first: we’ve sent you a new link.';
                        }
                        if (error.status === 429) {
                            return 'Too many tries. Wait a minute, then try again.';
                        }
                        return 'That email and password don’t match.';
                    }
                    await router.invalidate();
                    await router.navigate({ to: redirect ?? '/' });
                }}
            />
            <p className={cn(quietNote, 'mt-8')}>
                New to PADB?{' '}
                <Link to="/sign-up" className={cn(textLink, touchTarget)}>
                    Sign up
                </Link>
            </p>
        </>
    );
}
