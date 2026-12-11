import { Head } from '@inertiajs/react';
import { AccountForm, AccountSubmit, NewAccountPassword } from '@/components/account-form';
import { pageHeading } from '@/components/text';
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
                        <NewAccountPassword error={errors.password} />
                        <AccountSubmit processing={processing}>Verify email and sign in</AccountSubmit>
                    </>
                )}
            </AccountForm>
        </>
    );
}
