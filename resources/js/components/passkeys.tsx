import { Form as BaseForm } from '@base-ui/react/form';
import { router } from '@inertiajs/react';
import { usePasskeyRegister } from '@laravel/passkeys/react';
import { useRef, useState } from 'react';
import { AccountAlert } from '@/components/account-form';
import { quietNote } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Field, FieldDescription, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import type { SettingsProps } from '@/generated/types';
import { addPasskeyFailure, passkeyAddedOn } from '@/lib/passkey-messages';
import { useHydrated } from '@/lib/use-hydrated';

export function Passkeys({ passkeys }: Pick<SettingsProps, 'passkeys'>) {
    const [name, setName] = useState('');
    const [failure, setFailure] = useState('');
    const [status, setStatus] = useState('');
    const [removing, setRemoving] = useState(false);
    const add = useRef<HTMLButtonElement>(null);
    const hydrated = useHydrated();
    const registration = usePasskeyRegister({
        onSuccess: () => {
            setStatus(`${name.trim() || 'Passkey'} added. Use it next time you sign in.`);
            setName('');
            router.reload({ only: ['passkeys'] });
        },
        onError: error => setFailure(addPasskeyFailure(error)),
    });
    const busy = removing || registration.isLoading;

    function remove(id: string, label: string) {
        setFailure('');
        setStatus('');
        setRemoving(true);
        router.delete(`/user/passkeys/${id}`, {
            preserveScroll: true,
            onSuccess: () => {
                setStatus(`${label} removed. It can no longer sign you in.`);
                add.current?.focus();
            },
            onError: errors => setFailure(errors.passkey || 'Something went wrong. Try again.'),
            onFinish: () => setRemoving(false),
        });
    }

    return (
        <>
            <p className={quietNote}>Sign in with your fingerprint, face or screen lock instead of your password.</p>
            {passkeys.length ? (
                <ul aria-label="Your passkeys" className="mt-4 grid max-w-sm divide-y border-y">
                    {passkeys.map(({ id, name: label, createdAt }) => (
                        <li key={id} className="flex items-center justify-between gap-4 py-2">
                            <div className="min-w-0">
                                <p className="truncate text-sm font-medium">{label}</p>
                                {createdAt && hydrated && (
                                    <p className={quietNote}>{passkeyAddedOn(new Date(createdAt))}</p>
                                )}
                            </div>
                            {hydrated && (
                                <Button
                                    variant="outline"
                                    disabled={busy}
                                    focusableWhenDisabled
                                    aria-label={`Remove ${label}`}
                                    onClick={() => remove(id, label)}
                                >
                                    Remove
                                </Button>
                            )}
                        </li>
                    ))}
                </ul>
            ) : (
                <p className={`${quietNote} mt-4`}>No passkeys yet.</p>
            )}
            <BaseForm
                aria-label="Add a passkey"
                className="mt-4 grid max-w-sm gap-4"
                noValidate
                onSubmit={event => {
                    event.preventDefault();
                    setFailure('');
                    setStatus('');
                    void registration.register(name.trim() || 'Passkey');
                }}
            >
                <Field name="name">
                    <FieldLabel>Name</FieldLabel>
                    <Input
                        name="name"
                        value={name}
                        onChange={event => setName(event.target.value)}
                        maxLength={60}
                        autoComplete="off"
                    />
                    <FieldDescription>Optional, to tell your passkeys apart, e.g. Work laptop.</FieldDescription>
                </Field>
                {failure && <AccountAlert>{failure}</AccountAlert>}
                {hydrated && (
                    <Button
                        ref={add}
                        type="submit"
                        className="justify-self-start"
                        disabled={busy}
                        focusableWhenDisabled
                    >
                        Add a passkey
                    </Button>
                )}
            </BaseForm>
            {status && (
                <p role="status" className="mt-4">
                    {status}
                </p>
            )}
        </>
    );
}
