import { Head } from '@inertiajs/react';
import { AccountEmail, AccountForm, AccountSubmit, NewAccountPassword } from '@/components/account-form';
import { pageHeading } from '@/components/text';
import type { ResetPasswordProps } from '@/generated/types';

export default function ResetPassword({ email, token }: ResetPasswordProps) {
    return (
        <>
            <Head title="Reset password" />
            <h1 className={pageHeading}>Reset password</h1>
            <AccountForm action="/reset-password" className="mt-5 grid max-w-sm gap-4">
                {({ processing }) => (
                    <>
                        <input type="hidden" name="token" value={token} />
                        <AccountEmail id="resetpassword-email" value={email} readOnly />
                        <NewAccountPassword />
                        <AccountSubmit processing={processing}>Reset password</AccountSubmit>
                    </>
                )}
            </AccountForm>
        </>
    );
}
