import { Form as BaseForm } from '@base-ui/react/form';
import { Head, Link, useForm } from '@inertiajs/react';
import { useEffect } from 'react';
import { AccountAlert, AccountForm, AccountStatus, AccountSubmit, NewAccountPassword } from '@/components/account-form';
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
import { pageHeading, quietNote, textLink, touchTarget } from '@/components/text';
import { Button } from '@/components/ui/button';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { show as apiKeys } from '@/generated/routes/api_keys';
import { show as showContributor } from '@/generated/routes/contributors';
import {
    change_password,
    rename as renameUsername,
    revisions as yourRevisions,
    show,
    sign_out_everywhere,
} from '@/generated/routes/settings';
import type { SettingsProps } from '@/generated/types';
import { recordReviews } from '@/lib/review';
import { useHydrated } from '@/lib/use-hydrated';

export default function Settings({
    username,
    passkeys,
    revisions,
    pending_creation_type,
    revision_record,
    revision_state,
}: SettingsProps) {
    const pendingLabel = pending_creation_type && recordReviews[pending_creation_type].label;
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
                <BaseForm
                    aria-label="Change username"
                    className="grid max-w-sm gap-4"
                    noValidate
                    errors={rename.errors}
                    onSubmit={event => {
                        event.preventDefault();
                        const value = rename.data.username;
                        whenAccepted(() => submitUsername(value, true));
                    }}
                >
                    <Field name="username">
                        <FieldLabel>Username</FieldLabel>
                        <Input
                            name="username"
                            autoComplete="nickname"
                            value={rename.data.username}
                            onChange={event => rename.setData('username', event.target.value)}
                        />
                        <FieldError role="alert" />
                    </Field>
                    <AccountSubmit processing={rename.processing}>Change username</AccountSubmit>
                    {rename.recentlySuccessful && <p role="status">Your username has changed.</p>}
                </BaseForm>
            </Section>
            <Section title="Password">
                <AccountForm
                    action={change_password.url()}
                    aria-label="Change password"
                    className="grid max-w-sm gap-4"
                    resetOnSuccess
                    fieldErrors={({ password }) => ({ password })}
                >
                    {({ errors, processing, recentlySuccessful }) => (
                        <>
                            <Field name="current_password">
                                <FieldLabel>Current password</FieldLabel>
                                <Input name="current_password" type="password" autoComplete="current-password" />
                            </Field>
                            <NewAccountPassword />
                            {errors.current_password && <AccountAlert>{errors.current_password}</AccountAlert>}
                            <AccountSubmit processing={processing}>Change password</AccountSubmit>
                            {recentlySuccessful && <p role="status">Your password has changed.</p>}
                        </>
                    )}
                </AccountForm>
            </Section>
            <Section title="Passkeys">
                <Passkeys passkeys={passkeys} />
            </Section>
            <Section title="API keys">
                <p className={quietNote}>
                    Use PADB’s public API from your apps.{' '}
                    <Link className={`${textLink} ${touchTarget}`} href={apiKeys.url()}>
                        Manage API keys
                    </Link>
                </p>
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
                            {pendingLabel
                                && `Your new ${pendingLabel} is awaiting review. It appears on PADB once it’s accepted.`}
                        </AccountStatus>
                        {/* A Pending creation's record doesn't exist yet, so its Revisions aren't public. See ADR 0013 */}
                        <p className={`${quietNote} mb-4`}>
                            Anyone can read these on{' '}
                            <Link className={textLink} href={showContributor.url({ username })}>
                                your profile
                            </Link>
                            , except revisions proposing a new record until it’s accepted.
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
