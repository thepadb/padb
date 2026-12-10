import { Head, Link } from '@inertiajs/react';
import { AccountForm, AccountSubmit } from '@/components/account-form';
import { pageHeading, textLink, touchTarget } from '@/components/text';
import type { ConfirmAccountSwitchProps } from '@/generated/types';

export default function ConfirmAccountSwitch({
    action,
    currentEmail,
    targetEmail,
    confirmedAccount,
}: ConfirmAccountSwitchProps) {
    return (
        <>
            <Head title="Switch accounts?" />
            <h1 className={pageHeading}>Switch accounts?</h1>
            <p className="mt-2 break-words">
                You are signed in as <strong>{currentEmail}</strong>. This link is for <strong>{targetEmail}</strong>.
            </p>
            <p className="mt-2">Continue to switch accounts, or cancel to stay signed in as you are.</p>
            <AccountForm action={action} className="mt-5 grid max-w-sm gap-4">
                {({ processing }) => (
                    <>
                        <input type="hidden" name="confirmed_account" value={confirmedAccount} />
                        <div className="flex flex-wrap gap-2">
                            <AccountSubmit processing={processing}>Continue</AccountSubmit>
                            <Link href="/" className={`${textLink} ${touchTarget} px-3`}>
                                Cancel
                            </Link>
                        </div>
                    </>
                )}
            </AccountForm>
        </>
    );
}
