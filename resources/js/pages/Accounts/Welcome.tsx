import { Head } from '@inertiajs/react';
import { useState } from 'react';
import { AccountAlert, AccountForm, AccountSubmit, NewAccountPassword } from '@/components/account-form';
import { DeleteAccount } from '@/components/delete-account';
import { pageHeading, textLink } from '@/components/text';
import { Checkbox } from '@/components/ui/checkbox';
import { Field, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import type { WelcomeProps } from '@/generated/types';

export default function Welcome(props: WelcomeProps) {
    return (
        <>
            <Head title="Welcome" />
            <h1 className={pageHeading}>Welcome to PADB</h1>
            <p className="mt-2 max-w-prose text-muted-foreground">
                Choose the username shown beside your edits, set your password, and accept the contributor terms to
                start editing.
            </p>
            <WelcomeForm key={props.onboardingAccount} {...props} />
            <div className="mt-10">
                <DeleteAccount returnTo="/welcome" />
            </div>
        </>
    );
}

type WelcomeDraft = { username: string; password: string; termsAccepted: boolean };

function WelcomeForm({ onboardingAccount, redirect, termsVersion }: WelcomeProps) {
    const [draft, setDraft] = useState<WelcomeDraft>({ username: '', password: '', termsAccepted: false });

    return (
        <AccountForm
            action="/welcome"
            aria-label="Welcome"
            className="mt-6 grid max-w-sm gap-5"
            options={{ preserveState: 'errors' }}
        >
            {({ errors, processing }) => (
                <>
                    <input type="hidden" name="onboarding_account" value={onboardingAccount} />
                    {errors.onboarding_account && <AccountAlert>{errors.onboarding_account}</AccountAlert>}
                    <input type="hidden" name="redirect" value={redirect} />
                    <input type="hidden" name="terms_version" value={termsVersion} />
                    <WelcomeFields
                        draft={draft}
                        onChange={changes => setDraft(current => ({ ...current, ...changes }))}
                        errors={errors}
                        processing={processing}
                    />
                </>
            )}
        </AccountForm>
    );
}

export function WelcomeFields({
    draft,
    onChange,
    errors,
    processing,
}: {
    draft: WelcomeDraft;
    onChange: (changes: Partial<WelcomeDraft>) => void;
    errors: Partial<Record<'username' | 'password' | 'terms', string>>;
    processing: boolean;
}) {
    return (
        <>
            <div className="grid gap-1">
                <label htmlFor="username">Username</label>
                <Input
                    id="username"
                    name="username"
                    autoComplete="nickname"
                    required
                    value={draft.username}
                    onChange={event => onChange({ username: event.target.value })}
                    aria-invalid={!!errors.username}
                    aria-describedby={errors.username ? 'username-error' : 'username-hint'}
                />
                <p id="username-hint" className="text-sm text-muted-foreground">
                    Everyone can see it.
                </p>
                {errors.username && (
                    <p id="username-error" role="alert" className="text-destructive">
                        {errors.username}
                    </p>
                )}
            </div>
            <NewAccountPassword
                error={errors.password}
                value={draft.password}
                onChange={event => onChange({ password: event.target.value })}
            />
            <Field name="terms" invalid={!!errors.terms}>
                <FieldLabel id="terms-label" className="flex min-h-11 items-center gap-3 font-normal">
                    <Checkbox
                        name="terms"
                        value="on"
                        checked={draft.termsAccepted}
                        onCheckedChange={termsAccepted => onChange({ termsAccepted })}
                        aria-labelledby="terms-label"
                        aria-invalid={!!errors.terms}
                        aria-describedby={errors.terms ? 'terms-error' : undefined}
                    />
                    I accept the contributor terms
                </FieldLabel>
                <p className="text-sm text-muted-foreground">
                    <a className={textLink} href="/terms" target="_blank" rel="noreferrer">
                        Read the contributor terms
                    </a>{' '}
                    (opens in a new tab)
                </p>
                {errors.terms && (
                    <p id="terms-error" role="alert" className="text-destructive">
                        {errors.terms}
                    </p>
                )}
            </Field>
            <AccountSubmit
                processing={processing}
                disabled={!draft.username.trim() || !draft.password || !draft.termsAccepted}
            >
                Finish onboarding
            </AccountSubmit>
        </>
    );
}
