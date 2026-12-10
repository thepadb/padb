import { Head } from '@inertiajs/react';
import { AccountAlert, AccountForm, AccountSubmit } from '@/components/account-form';
import { DeleteAccount } from '@/components/delete-account';
import { Passkeys } from '@/components/passkeys';
import { Section } from '@/components/sheet';
import { pageHeading, quietNote } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import type { SettingsProps } from '@/generated/types';
import { useHydrated } from '@/lib/use-hydrated';

export default function Settings({ username, passkeys }: SettingsProps) {
    const hydrated = useHydrated();
    return (
        <>
            <Head title="Settings" />
            <h1 className={`${pageHeading} mb-6`}>Settings</h1>
            <Section title="Username">
                <AccountForm action="/settings/username" aria-label="Change username" className="grid max-w-sm gap-4">
                    {({ errors, processing, recentlySuccessful }) => (
                        <>
                            <label htmlFor="settings-username" className="grid gap-1">
                                Username
                                <Input
                                    id="settings-username"
                                    name="username"
                                    autoComplete="nickname"
                                    defaultValue={username ?? ''}
                                    aria-invalid={!!errors.username}
                                    aria-describedby={errors.username ? 'settings-username-error' : undefined}
                                />
                            </label>
                            {errors.username && (
                                <p id="settings-username-error" role="alert" className="text-destructive">
                                    {errors.username}
                                </p>
                            )}
                            <AccountSubmit processing={processing}>Change username</AccountSubmit>
                            {recentlySuccessful && <p role="status">Your username has changed.</p>}
                        </>
                    )}
                </AccountForm>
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
