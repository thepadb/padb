// A Contributor's passkeys in settings: adding one, and removing them. See ADR 0013
import { Form } from '@base-ui/react/form';
import { useRef, useState } from 'react';
import { AccountAlert, AccountStatus } from '@/components/account-form';
import { quietNote } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Field, FieldDescription, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { failureMessage } from '@/lib/account-messages';
import { authClient } from '@/lib/auth-client';
import { addPasskeyFailure, passkeyAddedOn, passkeyAdded, passkeyRemoved } from '@/lib/passkey-messages';
import { useAccountAction } from '@/lib/use-account-action';
import { useHydrated } from '@/lib/use-hydrated';

type Passkey = NonNullable<ReturnType<typeof authClient.useListPasskeys>['data']>[number];

/** What a passkey is called on the page: the name given when it was added, or just "Passkey". */
const passkeyName = (name?: string | null) => name || 'Passkey';

export function Passkeys() {
    const hydrated = useHydrated();
    const passkeys = authClient.useListPasskeys();
    const { busy, failure, status, setStatus, run } = useAccountAction();
    // Remade after each add, so the name typed doesn't linger
    const [formKey, setFormKey] = useState(0);
    const addButton = useRef<HTMLButtonElement>(null);

    const remove = async (id: string, name: string) => {
        if (!(await run(() => authClient.passkey.deletePasskey({ id }), failureMessage))) return;
        // Its button goes with it, so focus moves to Add rather than dropping to the page
        addButton.current?.focus();
        setStatus(passkeyRemoved(name));
    };

    return (
        <>
            <p className={quietNote}>Sign in with your fingerprint, face or screen lock instead of your password.</p>
            {/* Only once hydrated: the list comes from the browser */}
            {hydrated && passkeys.data && <PasskeyList passkeys={passkeys.data} busy={busy} remove={remove} />}
            <Form
                key={formKey}
                aria-label="Add a passkey"
                noValidate
                className="mt-4 grid max-w-sm gap-5"
                onFormSubmit={async (values: Record<string, unknown>) => {
                    const name = String(values.name ?? '').trim();
                    const added = await run(
                        () => authClient.passkey.addPasskey({ name: name || undefined }),
                        addPasskeyFailure,
                    );
                    if (!added) return;
                    setFormKey(formKey + 1);
                    setStatus(passkeyAdded(passkeyName(name)));
                }}
            >
                <Field name="name">
                    <FieldLabel>Name</FieldLabel>
                    <Input type="text" autoComplete="off" maxLength={60} />
                    <FieldDescription>Optional, to tell your passkeys apart, e.g. Work laptop.</FieldDescription>
                </Field>
                <AccountAlert>{failure}</AccountAlert>
                <div>
                    {/* Only once hydrated: pressed before then, it would do nothing */}
                    {hydrated && (
                        <Button ref={addButton} type="submit" disabled={busy} focusableWhenDisabled>
                            Add a passkey
                        </Button>
                    )}
                </div>
            </Form>
            <AccountStatus className="mt-4">{status}</AccountStatus>
        </>
    );
}

function PasskeyList({
    passkeys,
    busy,
    remove,
}: {
    passkeys: Array<Passkey>;
    busy: boolean;
    remove: (id: string, name: string) => Promise<void>;
}) {
    if (!passkeys.length) return <p className={`${quietNote} mt-4`}>No passkeys yet.</p>;
    return (
        <ul aria-label="Your passkeys" className="mt-4 grid max-w-sm divide-y border-y">
            {passkeys.map(passkey => {
                const name = passkeyName(passkey.name);
                return (
                    <li key={passkey.id} className="flex items-center justify-between gap-4 py-2">
                        <div className="min-w-0">
                            <p className="truncate text-sm font-medium">{name}</p>
                            <p className={quietNote}>{passkeyAddedOn(new Date(passkey.createdAt))}</p>
                        </div>
                        <Button
                            variant="outline"
                            disabled={busy}
                            focusableWhenDisabled
                            aria-label={`Remove ${name}`}
                            onClick={() => remove(passkey.id, name)}
                        >
                            Remove
                        </Button>
                    </li>
                );
            })}
        </ul>
    );
}
