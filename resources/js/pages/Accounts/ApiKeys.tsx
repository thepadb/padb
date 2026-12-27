import { Form as BaseForm } from '@base-ui/react/form';
import { Head, Link, router, useHttp } from '@inertiajs/react';
import { useRef, useState } from 'react';
import { AccountAlert } from '@/components/account-form';
import { Section } from '@/components/sheet';
import { pageHeading, quietNote, textLink, touchTarget } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { revoke, store } from '@/generated/routes/api_keys';
import { show as showSettings } from '@/generated/routes/settings';
import type { ApiKeysProps, ApiKeyView } from '@/generated/types';
import { dayOf } from '@/lib/revisions';
import { useHydrated } from '@/lib/use-hydrated';

const failed = 'Something went wrong. Try again.';

export default function ApiKeys({ keys }: ApiKeysProps) {
    const hydrated = useHydrated();
    const nameInput = useRef<HTMLInputElement>(null);
    const creation = useHttp<{ name: string; limit?: string }, { key: string }>({ name: '' });
    const [created, setCreated] = useState<{ name: string; key: string }>();
    const [failure, setFailure] = useState('');
    const [status, setStatus] = useState('');
    const [revoking, setRevoking] = useState(false);

    async function create() {
        setFailure('');
        setStatus('');
        const name = creation.data.name.trim();
        try {
            await creation.post(store.url(), {
                onSuccess: ({ key }) => {
                    setCreated({ name, key });
                    creation.reset();
                    router.reload({ only: ['keys'] });
                },
            });
        } catch {
            setFailure(failed);
        }
    }

    async function copy(key: string) {
        try {
            await navigator.clipboard.writeText(key);
            setStatus('Key copied.');
        } catch {
            setStatus('The key couldn’t be copied. Select it and copy it yourself.');
        }
    }

    function remove({ id, name, prefix }: ApiKeyView) {
        setFailure('');
        setStatus('');
        setRevoking(true);
        router.delete(revoke.url({ api_key: id }), {
            preserveScroll: true,
            onSuccess: () => {
                setCreated(current => (current?.key.startsWith(prefix) ? undefined : current));
                setStatus(`${name} revoked.`);
                nameInput.current?.focus();
            },
            onHttpException: () => {
                setFailure(failed);
                return false;
            },
            onNetworkError: () => {
                setFailure(failed);
                return false;
            },
            onFinish: () => setRevoking(false),
        });
    }

    return (
        <>
            <Head title="API keys" />
            <h1 className={`${pageHeading} mb-2`}>API keys</h1>
            <p className={`${quietNote} mb-6`}>
                Free keys for your apps to use PADB’s public API. You can have up to 5.{' '}
                <Link className={`${textLink} ${touchTarget}`} href={showSettings.url()}>
                    Back to Settings
                </Link>
            </p>
            <Section title="Create a key">
                <BaseForm
                    aria-label="Create an API key"
                    className="grid max-w-sm gap-4"
                    noValidate
                    errors={creation.errors}
                    onSubmit={event => {
                        event.preventDefault();
                        void create();
                    }}
                >
                    <Field name="name">
                        <FieldLabel>Name</FieldLabel>
                        <Input
                            ref={nameInput}
                            name="name"
                            value={creation.data.name}
                            onChange={event => creation.setData('name', event.target.value)}
                            autoComplete="off"
                        />
                        <FieldDescription>To tell your keys apart, e.g. Queue times app.</FieldDescription>
                        <FieldError role="alert" />
                    </Field>
                    {creation.errors.limit && <AccountAlert>{creation.errors.limit}</AccountAlert>}
                    {failure && <AccountAlert>{failure}</AccountAlert>}
                    {hydrated && (
                        <Button
                            type="submit"
                            className="justify-self-start"
                            disabled={creation.processing}
                            focusableWhenDisabled
                        >
                            Create key
                        </Button>
                    )}
                </BaseForm>
                <div role="status">
                    {created && (
                        <p className="mt-4 text-sm">{created.name} created. Copy it now: it won’t be shown again.</p>
                    )}
                </div>
                {created && (
                    <div className="mt-2 grid max-w-md gap-2">
                        <Input
                            readOnly
                            aria-label="Your new API key"
                            className="font-mono"
                            value={created.key}
                            onFocus={event => event.target.select()}
                        />
                        <Button variant="outline" className="justify-self-start" onClick={() => copy(created.key)}>
                            Copy key
                        </Button>
                    </div>
                )}
            </Section>
            <Section title="Your keys" className="pb-0">
                {keys.length ? (
                    <ul aria-label="Your API keys" className="grid max-w-xl divide-y border-y">
                        {keys.map(key => {
                            const { id, name, prefix, createdAt, lastUsedAt, blocked } = key;
                            return (
                                <li key={id} className="flex items-center justify-between gap-4 py-2">
                                    <div className="min-w-0">
                                        <p className="break-words text-sm font-medium">{name}</p>
                                        <p className={quietNote}>
                                            <code>{prefix}…</code>
                                        </p>
                                        {blocked && (
                                            <p className="text-sm">
                                                <span className="font-medium">Blocked.</span> Requests with this key are
                                                refused.
                                            </p>
                                        )}
                                        <p className={quietNote}>
                                            Created {dayOf(createdAt)} ·{' '}
                                            {lastUsedAt ? `Last used ${dayOf(lastUsedAt)}` : 'Never used'}
                                        </p>
                                    </div>
                                    {hydrated && (
                                        <Button
                                            variant="outline"
                                            disabled={revoking}
                                            focusableWhenDisabled
                                            aria-label={`Revoke ${name}`}
                                            onClick={() => remove(key)}
                                        >
                                            Revoke
                                        </Button>
                                    )}
                                </li>
                            );
                        })}
                    </ul>
                ) : (
                    <p className={quietNote}>No API keys yet.</p>
                )}
                <p role="status" className="mt-4 text-sm">
                    {status}
                </p>
            </Section>
        </>
    );
}
