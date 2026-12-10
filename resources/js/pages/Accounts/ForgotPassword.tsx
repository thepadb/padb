import { Head, Link } from '@inertiajs/react';
import { AccountAlert, AccountEmail, AccountForm, AccountSubmit } from '@/components/account-form';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import type { ForgotPasswordProps } from '@/generated/types';

export default function ForgotPassword({ expired }: ForgotPasswordProps) {
    return (
        <>
            <Head title="Forgot password" />
            <h1 className={pageHeading}>Forgot password</h1>
            <p className="mt-2 text-muted-foreground">We'll email you a reset link that works once, within an hour.</p>
            {expired && (
                <AccountAlert className="mt-4">
                    That link has expired or already been used. Ask for a new one below.
                </AccountAlert>
            )}
            <AccountForm action="/forgot-password" className="mt-5 grid max-w-sm gap-4">
                {({ errors, processing }) => (
                    <>
                        <label htmlFor="forgotpassword-email" className="grid gap-1">
                            Email address
                            <AccountEmail
                                id="forgotpassword-email"
                                required
                                aria-invalid={!!errors.email}
                                aria-describedby={errors.email ? 'forgotpassword-email-error' : undefined}
                            />
                            {errors.email && (
                                <AccountAlert id="forgotpassword-email-error">{errors.email}</AccountAlert>
                            )}
                        </label>
                        <AccountSubmit processing={processing}>Send reset link</AccountSubmit>
                    </>
                )}
            </AccountForm>
            <Link href="/sign-in" className={`${textLink} ${touchTarget} mt-5`}>
                Back to sign in
            </Link>
        </>
    );
}
