import { Head } from '@inertiajs/react';
import { AccountAlert, AccountForm, AccountSubmit } from '@/components/account-form';
import { pageHeading } from '@/components/text';
import { Input } from '@/components/ui/input';
import type { ChoosePasswordProps } from '@/generated/types';

export default function ChoosePassword({ action, email }: ChoosePasswordProps) {
    return (
        <>
            <Head title="Choose your password" />
            <h1 className={pageHeading}>Choose your password</h1>
            <p className="mt-2 break-all">Choose a new password to verify {email} and sign in.</p>
            <AccountForm action={action} className="mt-5 grid max-w-sm gap-4">
                {({ errors, processing }) => (
                    <>
                        <label htmlFor="choose-password" className="grid gap-1">
                            New password
                            <Input
                                id="choose-password"
                                name="password"
                                type="password"
                                autoComplete="new-password"
                                required
                                aria-invalid={!!errors.password}
                                aria-describedby={errors.password ? 'choose-password-error' : undefined}
                            />
                            {errors.password && (
                                <AccountAlert id="choose-password-error">{errors.password}</AccountAlert>
                            )}
                        </label>
                        <AccountSubmit processing={processing}>Verify email and sign in</AccountSubmit>
                    </>
                )}
            </AccountForm>
        </>
    );
}
