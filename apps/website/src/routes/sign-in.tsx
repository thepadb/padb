import { createFileRoute, Link, useRouter } from '@tanstack/react-router';
import { cn } from 'cn';
import { AccountAlert, AccountForm } from '@/components/account-form';
import { Button } from '@/components/ui/button';
import { pageHeading, quietNote, textLink, touchTarget } from '@/components/text';
import { failureMessage } from '@/lib/account-messages';
import { authClient } from '@/lib/auth-client';
import { passkeySignInFailure } from '@/lib/passkey-messages';
import { pathOnThisSite } from '@/lib/redirect';
import { useAccountAction } from '@/lib/use-account-action';
import { useHydrated } from '@/lib/use-hydrated';

type Search = { redirect?: string };

export const Route = createFileRoute('/sign-in')({
    validateSearch: (search: Record<string, unknown>): Search => ({ redirect: pathOnThisSite(search.redirect) }),
    head: () => ({ meta: [{ title: 'Sign in - Parks & Attractions Database' }] }),
    component: SignInPage,
});

function SignInPage() {
    const { redirect } = Route.useSearch();
    const router = useRouter();
    const signedIn = async () => {
        await router.invalidate();
        await router.navigate({ to: redirect ?? '/' });
    };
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
                    await signedIn();
                }}
            />
            <PasskeySignIn signedIn={signedIn} />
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

/** Signs in with a passkey added in settings; there is none on sign-up, since nobody signs up with one. */
function PasskeySignIn({ signedIn }: { signedIn: () => Promise<void> }) {
    const hydrated = useHydrated();
    const { busy, failure, run } = useAccountAction();
    // Only once hydrated: pressed before then, it would do nothing
    if (!hydrated) return null;
    return (
        <div className="mt-6 grid max-w-sm gap-4 border-t pt-6">
            <AccountAlert>{failure}</AccountAlert>
            <div>
                <Button
                    variant="outline"
                    disabled={busy}
                    focusableWhenDisabled
                    onClick={async () => {
                        if (!(await run(() => authClient.signIn.passkey(), passkeySignInFailure))) return;
                        await signedIn();
                    }}
                >
                    Sign in with a passkey
                </Button>
            </div>
        </div>
    );
}
