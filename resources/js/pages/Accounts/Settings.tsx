import { Head, Link, useForm } from '@inertiajs/react';
import { useEffect } from 'react';
import { AccountAlert, AccountForm, AccountStatus, AccountSubmit } from '@/components/account-form';
import { DeleteAccount } from '@/components/delete-account';
import { Passkeys } from '@/components/passkeys';
import { RevisionList } from '@/components/revision-list';
import { Section } from '@/components/sheet';
import {
    draftText,
    useResumeTermsDraft,
    useTermsDraft,
    useTermsDraftTracking,
    useTermsGate,
} from '@/components/terms-gate';
import { pageHeading, quietNote, textLink } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { show as showContributor } from '@/generated/routes/contributors';
import {
    change_password,
    rename as renameUsername,
    revisions as yourRevisions,
    show,
    sign_out_everywhere,
} from '@/generated/routes/settings';
import type { SettingsProps } from '@/generated/types';
import { useHydrated } from '@/lib/use-hydrated';

export default function Settings({
    username,
    passkeys,
    revisions,
    creation_pending,
    revision_record,
    revision_state,
}: SettingsProps) {
    const action = renameUsername.url();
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
                    action={change_password.url()}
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
                    <AccountForm action={sign_out_everywhere.url()} className="mt-3">
                        {({ processing }) => (
                            <Button type="submit" variant="outline" disabled={processing}>
                                Sign out everywhere
                            </Button>
                        )}
                    </AccountForm>
                )}
            </Section>
            {username && (
                <Section title="Your Revisions">
                    <div id="your-revisions">
                        <AccountStatus>
                            {creation_pending
                                && 'Your new Park is awaiting review. It appears on PADB once it’s accepted.'}
                        </AccountStatus>
                        {/* A Pending creation's Park doesn't exist yet, so its Revisions aren't public. See ADR 0013 */}
                        <p className={`${quietNote} mb-4`}>
                            Anyone can read these on{' '}
                            <Link className={textLink} href={showContributor.url({ username })}>
                                your profile
                            </Link>
                            , except a new Park’s until it’s accepted.
                        </p>
                        <RevisionList
                            key={`${revision_record ?? ''}:${revision_state ?? ''}:${revisions.revisions[0]?.id ?? ''}`}
                            page={revisions}
                            endpoint={after =>
                                yourRevisions.url({
                                    query: { after, record_id: revision_record, state: revision_state },
                                })
                            }
                            leading="mine"
                        />
                    </div>
                </Section>
            )}
            <DeleteAccount returnTo={show.url()} />
        </>
    );
}
