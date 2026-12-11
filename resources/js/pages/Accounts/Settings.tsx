import { Head, Link, useForm } from '@inertiajs/react';
import { useEffect } from 'react';
import { AccountAlert, AccountForm, AccountSubmit } from '@/components/account-form';
import { DeleteAccount } from '@/components/delete-account';
import { Passkeys } from '@/components/passkeys';
import { RevisionActionForm } from '@/components/revision-action-form';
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
import { Input } from '@/components/ui/input';
import { show as showContributor } from '@/generated/routes/contributors';
import type { SettingsProps } from '@/generated/types';
import { savedOn } from '@/lib/revisions';
import { reviewFieldNames } from '@/lib/review';
import { useHydrated } from '@/lib/use-hydrated';

function revisionsUrl(record: string | null, state: string | null, after?: string) {
    const query = new URLSearchParams();
    if (record) query.set('record_id', record);
    if (state) query.set('state', state);
    if (after) query.set('after', after);
    return `/settings${query.size ? `?${query}` : ''}#your-revisions`;
}

const stateNames: Record<string, string> = { pending: 'Pending', accepted: 'Accepted', rejected: 'Rejected' };

export default function Settings({
    username,
    passkeys,
    revisions,
    creation_pending,
    revision_record,
    revision_state,
}: SettingsProps) {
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
            {username && (
                <Section title="Your Revisions">
                    <div id="your-revisions">
                        {creation_pending && <p role="status">Your new Park is awaiting review.</p>}
                        {/* A Pending creation's Park doesn't exist yet, so its Revisions aren't public. See ADR 0013 */}
                        <p className={`${quietNote} mb-4`}>
                            Anyone can read these on{' '}
                            <Link className={textLink} href={showContributor.url({ username })}>
                                your profile
                            </Link>
                            , except a new Park’s until it’s accepted.
                        </p>
                        <form
                            method="get"
                            action="/settings#your-revisions"
                            className="mb-2 flex flex-wrap items-center gap-2"
                        >
                            {revision_record && <input type="hidden" name="record_id" value={revision_record} />}
                            <label className="flex items-center gap-2">
                                State
                                <select
                                    key={revision_state}
                                    name="state"
                                    className="h-11 rounded-md border border-input bg-card px-2 lg:h-9"
                                    defaultValue={revision_state ?? ''}
                                >
                                    <option value="">All states</option>
                                    <option value="pending">Pending</option>
                                    <option value="accepted">Accepted</option>
                                    <option value="rejected">Rejected</option>
                                </select>
                            </label>
                            <Button type="submit" variant="outline">
                                Filter
                            </Button>
                            {revision_record && (
                                <Link
                                    className={`${textLink} ${touchTarget}`}
                                    href={revisionsUrl(null, revision_state)}
                                >
                                    All Parks
                                </Link>
                            )}
                        </form>
                        {revisions.revisions.length === 0 ? (
                            <p className={quietNote}>No Revisions yet.</p>
                        ) : (
                            <ol aria-label="Your Revisions" className="divide-y text-sm">
                                {revisions.revisions.map(revision => (
                                    <li key={revision.id} className="py-2">
                                        <p className="font-medium break-words">
                                            {revision.record.name ?? 'A removed Park'}
                                        </p>
                                        {!revision_record && (
                                            <Link
                                                className={`${textLink} ${touchTarget}`}
                                                href={revisionsUrl(revision.record.id, revision_state)}
                                            >
                                                Revisions for {revision.record.name ?? 'this Park'}
                                            </Link>
                                        )}
                                        <p className={quietNote}>
                                            <time dateTime={revision.created_at}>{savedOn(revision.created_at)}</time>
                                            {' · '}
                                            {stateNames[revision.state] ?? revision.state}
                                        </p>
                                        {revision.withdrawn && <p role="status">Withdrawn.</p>}
                                        {revision.rejected_reason && <p>Reason: {revision.rejected_reason}</p>}
                                        {revision.superseded_fields.length > 0 && (
                                            <p>
                                                Not applied, as it changed since:{' '}
                                                {revision.superseded_fields
                                                    .map(field => reviewFieldNames[field] ?? field)
                                                    .join(', ')}
                                                .
                                            </p>
                                        )}
                                        {revision.state === 'pending' && hydrated && (
                                            <RevisionActionForm
                                                action={`/revisions/${revision.id}/withdraw`}
                                                className="mt-2"
                                            >
                                                {({ processing }) => (
                                                    <Button type="submit" variant="outline" disabled={processing}>
                                                        Withdraw
                                                    </Button>
                                                )}
                                            </RevisionActionForm>
                                        )}
                                    </li>
                                ))}
                            </ol>
                        )}
                        {revisions.next && (
                            <Link
                                className={`${textLink} ${touchTarget}`}
                                href={revisionsUrl(revision_record, revision_state, revisions.next)}
                            >
                                Older Revisions
                            </Link>
                        )}
                    </div>
                </Section>
            )}
            <DeleteAccount returnTo="/settings" />
        </>
    );
}
