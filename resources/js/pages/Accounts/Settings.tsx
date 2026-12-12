import { Head, useForm } from '@inertiajs/react';
import { useEffect } from 'react';
import { AccountAlert, AccountForm, AccountSubmit } from '@/components/account-form';
import { DeleteAccount } from '@/components/delete-account';
import { Passkeys } from '@/components/passkeys';
import { Section } from '@/components/sheet';
import {
    draftText,
    useResumeTermsDraft,
    useTermsDraft,
    useTermsDraftTracking,
    useTermsGate,
} from '@/components/terms-gate';
import { pageHeading, quietNote } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import type { SettingsProps } from '@/generated/types';
import { useHydrated } from '@/lib/use-hydrated';

export default function Settings({ username, passkeys }: SettingsProps) {
    const action = '/settings/username';
    const hydrated = useHydrated();
    const { ask, whenAccepted } = useTermsGate();
    const { data, discard } = useTermsDraft(action);
    const { track } = useTermsDraftTracking();
    const rename = useForm<{ username: string; terms_outdated?: string }>({ username: username ?? '' });
    const restored = draftText(data, 'username');
    const setUsername = rename.setData;
    useEffect(() => {
        if (restored !== undefined) setUsername('username', restored);
    }, [restored, setUsername]);
    const submitUsername = (value: string, retry: boolean) => {
        rename.transform(() => ({ username: value }));
        rename.post(action, {
            ...track(action, { username: value }),
            onSuccess: discard,
            onError: errors => {
                if (retry && errors.terms_outdated) {
                    rename.clearErrors();
                    ask(() => submitUsername(value, false));
                }
            },
        });
    };
    useResumeTermsDraft(action, data => {
        const value = draftText(data, 'username');
        if (value !== undefined) submitUsername(value, false);
    });
    return (
        <>
            <Head title="Settings" />
            <h1 className={`${pageHeading} mb-6`}>Settings</h1>
            <Section title="Username">
                <form
                    aria-label="Change username"
                    className="grid max-w-sm gap-4"
                    noValidate
                    onSubmit={event => {
                        event.preventDefault();
                        const value = rename.data.username;
                        whenAccepted(() => submitUsername(value, true));
                    }}
                >
                    <label htmlFor="settings-username" className="grid gap-1">
                        Username
                        <Input
                            id="settings-username"
                            name="username"
                            autoComplete="nickname"
                            value={rename.data.username}
                            onChange={event => rename.setData('username', event.target.value)}
                            aria-invalid={!!rename.errors.username}
                            aria-describedby={rename.errors.username ? 'settings-username-error' : undefined}
                        />
                    </label>
                    {rename.errors.username && (
                        <p id="settings-username-error" role="alert" className="text-destructive">
                            {rename.errors.username}
                        </p>
                    )}
                    <AccountSubmit processing={rename.processing}>Change username</AccountSubmit>
                    {rename.recentlySuccessful && <p role="status">Your username has changed.</p>}
                </form>
            </Section>
            <Section title="Password">
                <AccountForm
                    action="/settings/password"
                    aria-label="Change password"
                    className="grid max-w-sm gap-4"
                    resetOnSuccess
                >
                    {({ errors, processing, recentlySuccessful }) => (
                        <>
                            <label htmlFor="settings-current-password" className="grid gap-1">
                                Current password
                                <Input
                                    id="settings-current-password"
                                    name="current_password"
                                    type="password"
                                    autoComplete="current-password"
                                />
                            </label>
                            <label htmlFor="settings-new-password" className="grid gap-1">
                                New password
                                <Input
                                    id="settings-new-password"
                                    name="password"
                                    type="password"
                                    autoComplete="new-password"
                                />
                            </label>
                            {(errors.current_password || errors.password) && (
                                <AccountAlert>{errors.current_password || errors.password}</AccountAlert>
                            )}
                            <AccountSubmit processing={processing}>Change password</AccountSubmit>
                            {recentlySuccessful && <p role="status">Your password has changed.</p>}
                        </>
                    )}
                </AccountForm>
            </Section>
            <Section title="Passkeys">
                <Passkeys passkeys={passkeys} />
            </Section>
            <Section title="Sessions">
                <p className={quietNote}>End every session, including this one.</p>
                {hydrated && (
                    <AccountForm action="/settings/sign-out-everywhere" className="mt-3">
                        {({ processing }) => (
                            <Button type="submit" variant="outline" disabled={processing}>
                                Sign out everywhere
                            </Button>
                        )}
                    </AccountForm>
                )}
            </Section>
            <DeleteAccount returnTo="/settings" />
        </>
    );
}
