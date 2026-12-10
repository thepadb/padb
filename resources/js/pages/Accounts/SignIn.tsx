import { Head, Link } from '@inertiajs/react';
import { NotSupportedError, UserCancelledError } from '@laravel/passkeys';
import { usePasskeyVerify } from '@laravel/passkeys/react';
import { useRef, useState } from 'react';
import { AccountAlert, AccountEmail, AccountForm, AccountSubmit } from '@/components/account-form';
import { pageHeading, quietNote, textLink, touchTarget } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import type { SignInProps } from '@/generated/types';
import { passkeySignInFailure } from '@/lib/passkey-messages';
import { useHydrated } from '@/lib/use-hydrated';

export default function SignIn({ redirect }: SignInProps) {
    const link = `/sign-in-link?${new URLSearchParams({ redirect })}`;
    const hydrated = useHydrated();
    const [passkeyFailure, setPasskeyFailure] = useState('');
    const manualPasskey = useRef(false);
    const passkey = usePasskeyVerify({
        autofill: true,
        routes: { options: `/passkeys/login/options?${new URLSearchParams({ redirect })}` },
        onSuccess: result => window.location.assign(result.redirect ?? '/'),
        onError: error => {
            if (manualPasskey.current || !(error instanceof UserCancelledError || error instanceof NotSupportedError)) {
                setPasskeyFailure(passkeySignInFailure(error));
            }
            manualPasskey.current = false;
        },
    });
    return (
        <>
            <Head title="Sign in" />
            <h1 className={pageHeading}>Sign in</h1>
            <AccountForm action="/sign-in" aria-label="Sign in" className="mt-5 grid max-w-sm gap-4">
                {({ errors, processing }) => (
                    <>
                        <input type="hidden" name="redirect" value={redirect} />
                        <label htmlFor="signin-email" className="grid gap-1">
                            Email address
                            <AccountEmail id="signin-email" autoComplete="username webauthn" required />
                        </label>
                        <label htmlFor="signin-password" className="grid gap-1">
                            Password
                            <Input
                                id="signin-password"
                                name="password"
                                type="password"
                                autoComplete="current-password"
                                required
                            />
                        </label>
                        {(errors.email || errors.password) && (
                            <AccountAlert>{errors.email || errors.password}</AccountAlert>
                        )}
                        <AccountSubmit processing={processing}>Sign in</AccountSubmit>
                    </>
                )}
            </AccountForm>
            {hydrated && (
                <div className="mt-5 grid max-w-sm justify-items-start gap-2">
                    {passkeyFailure && <AccountAlert>{passkeyFailure}</AccountAlert>}
                    <Button
                        variant="outline"
                        disabled={passkey.isLoading}
                        onClick={() => {
                            manualPasskey.current = true;
                            setPasskeyFailure('');
                            void passkey.verify();
                        }}
                    >
                        Sign in with a passkey
                    </Button>
                </div>
            )}
            <p className={`${quietNote} mt-5`}>
                <Link href={link} className={`${textLink} ${touchTarget}`}>
                    Email me a sign-in link
                </Link>
                {' · '}
                <Link href="/forgot-password" className={`${textLink} ${touchTarget}`}>
                    Forgot password?
                </Link>
            </p>
            <p className={`${quietNote} mt-2`}>
                No account yet?{' '}
                <Link href="/sign-up" className={`${textLink} ${touchTarget}`}>
                    Sign up
                </Link>
            </p>
        </>
    );
}
