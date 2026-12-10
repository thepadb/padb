import { Head } from '@inertiajs/react';
import { AccountAlert, AccountEmail, AccountForm, AccountSubmit } from '@/components/account-form';
import { pageHeading } from '@/components/text';
import { Input } from '@/components/ui/input';
import type { ResetPasswordProps } from '@/generated/types';

export default function ResetPassword({ email, token }: ResetPasswordProps) {
    return (
        <>
            <Head title="Reset password" />
            <h1 className={pageHeading}>Reset password</h1>
            <AccountForm action="/reset-password" className="mt-5 grid max-w-sm gap-4">
                {({ errors, processing }) => (
                    <>
                        <input type="hidden" name="token" value={token} />
                        <label htmlFor="resetpassword-email" className="grid gap-1">
                            Email address
                            <AccountEmail id="resetpassword-email" value={email} readOnly />
                        </label>
                        <label htmlFor="resetpassword-password" className="grid gap-1">
                            New password
                            <Input
                                id="resetpassword-password"
                                name="password"
                                type="password"
                                autoComplete="new-password"
                                required
                                aria-invalid={!!errors.password}
                                aria-describedby={errors.password ? 'resetpassword-password-error' : undefined}
                            />
                            {errors.password && (
                                <AccountAlert id="resetpassword-password-error">{errors.password}</AccountAlert>
                            )}
                        </label>
                        {errors.email && <AccountAlert>{errors.email}</AccountAlert>}
                        <AccountSubmit processing={processing}>Reset password</AccountSubmit>
                    </>
                )}
            </AccountForm>
        </>
    );
}
