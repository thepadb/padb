import { Head, Link } from '@inertiajs/react';
import { AccountAlert, AccountEmail, AccountForm, AccountSubmit } from '@/components/account-form';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import type { SignInLinkProps } from '@/generated/types';

export default function SignInLink({ redirect, expired }: SignInLinkProps) {
    return (
        <>
            <Head title="Sign in by email" />
            <h1 className={pageHeading}>Sign in by email</h1>
            <p className="mt-2 text-muted-foreground">We'll email you a link that works once, within 5 minutes.</p>
            {expired && (
                <AccountAlert className="mt-4">
                    That link has expired or already been used. Ask for a new one below.
                </AccountAlert>
            )}
            <AccountForm action="/sign-in-link" className="mt-5 grid max-w-sm gap-4">
                {({ errors, processing }) => (
                    <>
                        <input type="hidden" name="redirect" value={redirect} />
                        <label htmlFor="signinlink-email" className="grid gap-1">
                            Email address
                            <AccountEmail
                                id="signinlink-email"
                                required
                                aria-invalid={!!errors.email}
                                aria-describedby={errors.email ? 'signinlink-email-error' : undefined}
                            />
                            {errors.email && <AccountAlert id="signinlink-email-error">{errors.email}</AccountAlert>}
                        </label>
                        <AccountSubmit processing={processing}>Send sign-in link</AccountSubmit>
                    </>
                )}
            </AccountForm>
            <Link href={`/sign-in?${new URLSearchParams({ redirect })}`} className={`${textLink} ${touchTarget} mt-5`}>
                Sign in with a password
            </Link>
        </>
    );
}
