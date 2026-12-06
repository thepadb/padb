// A Contributor's settings: their username, their password, their passkeys, signing out everywhere, their Revisions,
// and deleting their account. See ADR 0013
import { Form } from '@base-ui/react/form';
import { createFileRoute, redirect, useRouter } from '@tanstack/react-router';
import { useState } from 'react';
import { AccountAlert, AccountForm, AccountStatus } from '@/components/account-form';
import { DeleteAccount } from '@/components/delete-account';
import { Passkeys } from '@/components/passkeys';
import { Section } from '@/components/sheet';
import { useTermsGate } from '@/components/terms-gate';
import { pageHeading, quietNote } from '@/components/text';
import { Button } from '@/components/ui/button';
import { UsernameField } from '@/components/username-field';
import { YourRevisions } from '@/components/your-revisions';
import { failureMessage } from '@/lib/account-messages';
import { authClient } from '@/lib/auth-client';
import { getMyRevisions } from '@/lib/my-revisions';
import { yourRevisionsId } from '@/lib/revisions';
import { changeUsername } from '@/lib/settings';
import { useAccountAction } from '@/lib/use-account-action';
import { useHydrated } from '@/lib/use-hydrated';
import { usernameProblem } from '@/lib/username';
import { canEdit } from '@/lib/viewer';

export const Route = createFileRoute('/settings')({
    // `created=pending` when a Park they've just created is awaiting review. See ADR 0013
    validateSearch: (search: Record<string, unknown>): { created?: 'pending' } =>
        search.created === 'pending' ? { created: 'pending' } : {},
    // Someone signed in but not onboarded is sent to the welcome page by the root route first. See ADR 0013
    beforeLoad: ({ context: { viewer } }) => {
        if (!viewer) throw redirect({ to: '/sign-in', search: { redirect: '/settings' } });
        // Whether they've onboarded is unknown while the internal API can't say, so there's no username to change
        if (!canEdit(viewer)) throw redirect({ to: '/' });
    },
    loader: () => getMyRevisions({ data: undefined }),
    head: () => ({ meta: [{ title: 'Settings - Parks & Attractions Database' }] }),
    component: SettingsPage,
});

function SettingsPage() {
    const firstPage = Route.useLoaderData();
    const { created } = Route.useSearch();
    const username = Route.useRouteContext().viewer?.username;
    return (
        <>
            <h1 className={`${pageHeading} mb-6`}>Settings</h1>
            <Section title="Username">
                <UsernameForm />
            </Section>
            <Section title="Password">
                <PasswordForm />
            </Section>
            <Section title="Passkeys">
                <Passkeys />
            </Section>
            <Section title="Sessions">
                <SignOutEverywhere />
            </Section>
            <Section title="Your Revisions" id={yourRevisionsId}>
                <YourRevisions firstPage={firstPage} created={created === 'pending'} username={username} />
            </Section>
            <Section title="Delete account" className="pb-0">
                <DeleteAccount />
            </Section>
        </>
    );
}

function UsernameForm() {
    const { viewer } = Route.useRouteContext();
    const router = useRouter();
    const hydrated = useHydrated();
    const [error, setError] = useState<string>();
    const [failure, setFailure] = useState('');
    const [done, setDone] = useState('');
    const [busy, setBusy] = useState(false);
    const terms = useTermsGate();
    const rename = async (username: string) => {
        setBusy(true);
        const result = await changeUsername({ data: { username } });
        setBusy(false);
        if (result && 'username' in result) return setError(result.username);
        if (result) return setFailure(result.failure);
        setDone(`Your username is now ${username}.`);
        await router.invalidate();
    };
    return (
        <>
            <Form
                aria-label="Change username"
                errors={error ? { username: error } : {}}
                noValidate
                className="grid max-w-sm gap-5"
                onFormSubmit={async (values: Record<string, unknown>) => {
                    const username = String(values.username ?? '').trim();
                    const problem = usernameProblem(username);
                    setError(problem);
                    setFailure('');
                    setDone('');
                    if (problem) return;
                    // A rename is refused until they accept the current contributor terms. See ADR 0013
                    terms.whenAccepted(() => rename(username));
                }}
            >
                <UsernameField
                    defaultValue={viewer?.username ?? ''}
                    description="Everyone can see it, beside all your edits, old ones too."
                />
                <AccountAlert>{failure}</AccountAlert>
                {/* Only once hydrated: pressed before then, it would do nothing */}
                <div>
                    {hydrated
                    // Focusable while it sends, so focus isn't dropped
                    && (
                        <Button type="submit" disabled={busy} focusableWhenDisabled>
                            Change username
                        </Button>
                    )}
                </div>
            </Form>
            <AccountStatus className="mt-4">{done}</AccountStatus>
        </>
    );
}

function PasswordForm() {
    const [done, setDone] = useState('');
    // Remade after each change, so the passwords typed don't linger in it
    const [changes, setChanges] = useState(0);
    return (
        <>
            <p className={quietNote}>Changing it signs you out everywhere else.</p>
            <AccountForm
                key={changes}
                action="Change password"
                email={false}
                password="change"
                passwordLabel="New password"
                submit={async ({ currentPassword, password }) => {
                    setDone('');
                    const { error } = await authClient.changePassword({
                        currentPassword,
                        newPassword: password,
                        // Whoever knew the old password is signed out, as a reset does
                        revokeOtherSessions: true,
                    });
                    if (error) {
                        return failureMessage(
                            error,
                            error.code === 'INVALID_PASSWORD' ? "That isn't your current password." : undefined,
                        );
                    }
                    setChanges(changes + 1);
                    setDone('Your password has changed.');
                }}
            />
            <AccountStatus className="mt-4">{done}</AccountStatus>
        </>
    );
}

function SignOutEverywhere() {
    const router = useRouter();
    const hydrated = useHydrated();
    const { busy, failure, run } = useAccountAction();
    return (
        <>
            <p className={quietNote}>Signs you out on every device and browser, this one too.</p>
            <AccountAlert className="mt-4">{failure}</AccountAlert>
            <div className="mt-4">
                {/* Only once hydrated: pressed before then, it would do nothing */}
                {hydrated && (
                    <Button
                        variant="outline"
                        disabled={busy}
                        focusableWhenDisabled
                        onClick={async () => {
                            if (!(await run(() => authClient.revokeSessions(), failureMessage))) return;
                            await router.navigate({ to: '/' });
                            await router.invalidate();
                        }}
                    >
                        Sign out everywhere
                    </Button>
                )}
            </div>
        </>
    );
}
