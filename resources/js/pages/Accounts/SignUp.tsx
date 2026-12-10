import { Head, Link } from '@inertiajs/react';
import { AccountEmail, AccountForm, AccountSubmit } from '@/components/account-form';
import { pageHeading, quietNote, textLink, touchTarget } from '@/components/text';
import { Input } from '@/components/ui/input';
import type { SignUpProps } from '@/generated/types';

export default function SignUp({ signupsOpen }: SignUpProps) {
    return (
        <>
            <Head title="Sign up" />
            <h1 className={pageHeading}>Sign up</h1>
            {signupsOpen ? (
                <>
                    <p className="mt-2 text-muted-foreground">
                        Sign up with your email address. We'll send you a link to verify it before you sign in.
                    </p>
                    <AccountForm action="/sign-up" aria-label="Sign up" className="mt-5 grid max-w-sm gap-4">
                        {({ errors, processing }) => (
                            <>
                                <div className="grid gap-1">
                                    <label htmlFor="signup-email">Email address</label>
                                    <AccountEmail
                                        id="signup-email"
                                        required
                                        aria-invalid={!!errors.email}
                                        aria-describedby={errors.email ? 'signup-email-error' : undefined}
                                    />
                                    {errors.email && (
                                        <p id="signup-email-error" role="alert" className="text-destructive">
                                            {errors.email}
                                        </p>
                                    )}
                                </div>
                                <div className="grid gap-1">
                                    <label htmlFor="signup-password">Password</label>
                                    <Input
                                        id="signup-password"
                                        name="password"
                                        type="password"
                                        autoComplete="new-password"
                                        required
                                        aria-invalid={!!errors.password}
                                        aria-describedby={errors.password ? 'signup-password-error' : undefined}
                                    />
                                    {errors.password && (
                                        <p id="signup-password-error" role="alert" className="text-destructive">
                                            {errors.password}
                                        </p>
                                    )}
                                </div>
                                <AccountSubmit processing={processing}>Sign up</AccountSubmit>
                            </>
                        )}
                    </AccountForm>
                </>
            ) : (
                <p className="mt-2 text-muted-foreground">
                    Sign-ups are closed for now, while we build review of edits. They'll open once anyone's edits can be
                    checked before they go live.
                </p>
            )}
            <p className={`${quietNote} mt-8`}>
                Already signed up?{' '}
                <Link href="/sign-in" className={`${textLink} ${touchTarget}`}>
                    Sign in
                </Link>
            </p>
        </>
    );
}
